// SPDX-License-Identifier: MIT
import Foundation

struct Run {
    static func helper(_ name:String) throws -> URL {
        let file = Bundle.main.bundleURL.appendingPathComponent("Contents/Helpers/"+name)
        try ensureStudio(FileManager.default.isExecutableFile(atPath:file.path),"Rebuild Studio to install \(name).")
        return file
    }
    static func execute(_ url:URL,_ args:[String],directory:URL? = nil,input:Data? = nil,
                        limit:Int=524288,timeout:TimeInterval=120,showErrors:Bool=false) throws -> Data {
        let p = Process()
        p.executableURL = url
        p.arguments = args
        p.currentDirectoryURL = directory ?? URL(fileURLWithPath:"/")
        let home = FileManager.default.homeDirectoryForCurrentUser.path
        p.environment = ["HOME":home,"PATH":home+"/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin",
                         "LANG":"en_US.UTF-8","TMPDIR":FileManager.default.temporaryDirectory.path]
        let writer = Pipe(), reader = Pipe()
        p.standardOutput = reader
        p.standardError = showErrors ? reader : FileHandle.nullDevice
        p.standardInput = input == nil ? FileHandle.nullDevice : writer
        try p.run()
        if let input {
            DispatchQueue.global().async {
                try? writer.fileHandleForWriting.write(contentsOf:input)
                try? writer.fileHandleForWriting.close()
            }
        }
        let deadline = DispatchWorkItem { if p.isRunning { p.terminate() } }
        DispatchQueue.global().asyncAfter(deadline:.now()+timeout,execute:deadline)
        defer { deadline.cancel() }
        var result = Data()
        while let bytes = try reader.fileHandleForReading.read(upToCount:16384),!bytes.isEmpty {
            if result.count + bytes.count > limit {
                p.terminate()
                throw StudioError("Tool output exceeded its limit.")
            }
            result.append(bytes)
        }
        p.waitUntilExit()
        guard p.terminationStatus==0 else {
            throw StudioError(showErrors && !result.isEmpty ? String(decoding:result.suffix(3600),as:UTF8.self) :
                "\(url.lastPathComponent) could not complete the request. No changes applied.")
        }
        return result
    }
}
