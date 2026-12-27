// SPDX-License-Identifier: MIT
import Foundation
import Darwin

// A swap leaves the exact displaced inode in the private transaction directory.
// Its identity also tells recovery whether a step completed before a crash.
struct SaveTransaction {
    struct Entry: Codable {
        let file, stage, before, after: String
        let original, replacement: UInt64
    }
    let root, journal: URL
    let identity: UInt64
    let fm = FileManager.default
    init(root:URL, identity:UInt64) throws {
        self.root = root
        self.identity = identity
        let path = Data(root.path.utf8).fingerprint
        journal = try PrivateFiles.folder("Recovery").appendingPathComponent(path)
    }
    private func synced(_ fd:Int32) throws {
        try ensureStudio(fsync(fd)==0,"Could not synchronize the save directory.")
    }
    private func coordinated<T>(_ perform:(Int32) throws -> T) throws -> T {
        let dir = open(root.path,O_NOFOLLOW | O_DIRECTORY | O_CLOEXEC | O_RDONLY)
        guard dir >= 0 else { throw StudioError("Project folder is unavailable.") }
        defer { close(dir) }
        var info = stat()
        try ensureStudio(fstat(dir,&info)==0 && info.st_ino==identity && flock(dir,LOCK_EX|LOCK_NB)==0,
                         "Project was replaced or is being saved elsewhere.")
        return try perform(dir)
    }
    private func exchange(_ e:Entry, _ fd:Int32, reverse:Bool) throws {
        let components = e.file.components(separatedBy:"/")
        try ensureStudio(components.allSatisfy { !["",".",".."].contains($0) && !$0.contains("\0") } &&
                         UUID(uuidString:e.stage) != nil)
        let parent = components.dropLast().joined(separator:"/")
        let dest = openat(fd,parent.isEmpty ? "." : parent,O_DIRECTORY | O_NOFOLLOW_ANY | O_CLOEXEC | O_RDONLY)
        guard dest >= 0 else { throw StudioError("The destination folder changed.") }
        defer { close(dest) }
        let j = open(journal.path,O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC | O_RDONLY)
        guard j >= 0 else { throw StudioError("The recovery folder is unavailable.") }
        defer { close(j) }
        let name = components.last!
        let swap = e.original != 0
        var st = stat()
        let current = fstatat(dest,name,&st,AT_SYMLINK_NOFOLLOW)
        if !swap && !reverse {
            try ensureStudio(current != 0 && errno==ENOENT)
        } else {
            try ensureStudio(current == 0 && st.st_ino == (reverse ? e.replacement : e.original) && st.st_nlink==1)
            let previous = try SourceFile.read(e.file,in:root)
            try ensureStudio(previous.bytes.fingerprint == (reverse ? e.after : e.before))
        }
        let rc = reverse && !swap ? renameatx_np(dest,name,j,e.stage,UInt32(RENAME_EXCL)) :
            renameatx_np(j,e.stage,dest,name,UInt32(swap ? RENAME_SWAP : RENAME_EXCL))
        try ensureStudio(rc==0,"The file system could not safely replace \(name).")
        try synced(dest)
        try synced(j)
        if swap {
            let displaced = try SourceFile.read(e.stage,in:journal)
            try ensureStudio(displaced.inode == (reverse ? e.replacement : e.original) &&
                             displaced.bytes.fingerprint == (reverse ? e.after : e.before),
                             "A concurrent edit was preserved in recovery.")
        }
    }
    private func cleanup(_ dir:Int32) throws {
        let done = journal.deletingLastPathComponent().appendingPathComponent("closed-"+UUID().uuidString)
        try fm.moveItem(at:journal,to:done)
        try synced(dir)
        try fm.removeItem(at:done)
    }
    func recover() throws {
        guard fm.fileExists(atPath:journal.path) else { return }
        try coordinated { rootFD in
            let parent = open(journal.deletingLastPathComponent().path,O_DIRECTORY | O_RDONLY | O_CLOEXEC)
            guard parent >= 0 else { throw StudioError("Recovery unavailable.") }
            defer { close(parent) }
            guard fm.fileExists(atPath:journal.appendingPathComponent("ready").path) else {
                try cleanup(parent)
                return
            }
            let entries = try JSONDecoder().decode([Entry].self,from:SourceFile.read("manifest",in:journal).bytes)
            let committed = fm.fileExists(atPath:journal.appendingPathComponent("commit").path)
            var conflict = false
            for entry in entries.reversed() {
                let current = try? SourceFile.read(entry.file,in:root)
                let installed = current?.inode == entry.replacement && current?.bytes.fingerprint == entry.after
                if committed {
                    if !installed { conflict = true }
                } else if installed {
                    do {
                        if entry.original != 0 {
                            let backup = try SourceFile.read(entry.stage,in:journal)
                            try ensureStudio(backup.inode==entry.original && backup.bytes.fingerprint==entry.before)
                        }
                        try exchange(entry,rootFD,reverse:true)
                    } catch { conflict = true }
                } else if (try? SourceFile.read(entry.stage,in:journal))?.inode != entry.replacement {
                    conflict = true
                }
            }
            try ensureStudio(!conflict,"An external edit conflicts with recovery. Private originals retained at \(journal.path).")
            try cleanup(parent)
        }
    }

    func save(original:[String:SourceFile], files:[String:Data], beforeWrite:(Int)throws -> Void = {_ in}) throws {
        try recover()
        do {
            try coordinated { rootFD in
                try ensureStudio(Set(original.keys).isSubset(of:files.keys))
                for (name, expected) in original {
                    let current = try SourceFile.read(name,in:root)
                    try ensureStudio(current==expected,"\(name) changed on disk. Your draft is still open.")
                }
                try fm.createDirectory(at:journal,withIntermediateDirectories:false,attributes:[.posixPermissions:0o700])
                let parent = open(journal.deletingLastPathComponent().path,O_DIRECTORY | O_RDONLY | O_CLOEXEC)
                defer { if parent >= 0 { close(parent) } }
                let staging = open(journal.path,O_DIRECTORY | O_RDONLY | O_CLOEXEC)
                defer { if staging >= 0 { close(staging) } }
                try synced(parent)
                var entries = [Entry]()
                for name in files.keys.sorted() {
                    guard let bytes = files[name], original[name]?.bytes != bytes else { continue }
                    try ensureStudio(original[name] != nil || name==settingsFile, "Unlisted file.")
                    if name == settingsFile && original[name] == nil {
                        if mkdirat(rootFD,".rgb-studio",0o700) != 0 && errno != EEXIST { throw StudioError("Cannot create settings.") }
                    }
                    let stage = UUID().uuidString
                    try PrivateFiles.write(bytes,at:journal.appendingPathComponent(stage))
                    let f = try SourceFile.read(stage,in:journal)
                    try ensureStudio(f.bytes==bytes)
                    if let prior = original[name] {
                        try ensureStudio(f.device==prior.device,"Choose a project on the same volume as Application Support.")
                        try PrivateFiles.write(prior.bytes,at:journal.appendingPathComponent(stage+".original"))
                    }
                    entries.append(Entry(file:name,stage:stage,before:original[name]?.bytes.fingerprint ?? "",
                                         after:bytes.fingerprint,original:original[name]?.inode ?? 0,replacement:f.inode))
                }
                try PrivateFiles.write(JSONEncoder().encode(entries),at:journal.appendingPathComponent("manifest"))
                try synced(staging)
                try PrivateFiles.write(Data(),at:journal.appendingPathComponent("ready"))
                try synced(staging)
                for (i,e) in entries.enumerated() {
                    try beforeWrite(i)
                    try exchange(e,rootFD,reverse:false)
                }
                for (name,bytes) in files {
                    let version = try SourceFile.read(name,in:root)
                    try ensureStudio(version.bytes==bytes && version.inode == (entries.first{$0.file==name}?.replacement ?? original[name]?.inode))
                }
                try synced(rootFD)
                try PrivateFiles.write(Data(),at:journal.appendingPathComponent("commit"))
                try synced(staging)
                try cleanup(parent)
            }
        } catch {
            try recover()
            throw error
        }
    }
}
