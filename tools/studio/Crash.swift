import Darwin
// SPDX-License-Identifier: MIT
import Foundation

let settingsFile = ".rgb-studio/settings.json"

// Each death is a separate process. No Swift defer, catch or rollback runs.
@main struct Crash {
  static func main() throws {
    let fm = FileManager.default
    if CommandLine.arguments.count == 3 {
      let root = URL(fileURLWithPath: CommandLine.arguments[1])
      var st = stat()
      try ensureStudio(lstat(root.path, &st) == 0)
      let transaction = try SaveTransaction(root: root, identity: st.st_ino)
      let files = ["a", "b"]
      let original = try Dictionary(
        uniqueKeysWithValues: files.map { ($0, try SourceFile.read($0, in: root)) })
      var changed = original.mapValues { _ in Data("after".utf8) }
      changed[settingsFile] = Data("settings".utf8)
      try transaction.save(
        original: original, files: changed,
        checkpoint: { stage in
          if stage == CommandLine.arguments[2] { _exit(88) }
        })
      throw StudioError("No crash point")
    }
    for step in ["ready", "exchange0", "exchange1", "exchange2", "commit", "conflict"] {
      let root = try PrivateFiles.folder("CrashTests/" + UUID().uuidString)
      defer { try? fm.removeItem(at: root) }
      for file in ["a", "b"] {
        try PrivateFiles.write(Data("before".utf8), at: root.appendingPathComponent(file))
      }
      let p = Process()
      p.executableURL = URL(fileURLWithPath: CommandLine.arguments[0])
      p.arguments = [root.path, step == "conflict" ? "exchange1" : step]
      try p.run()
      p.waitUntilExit()
      try ensureStudio(p.terminationStatus == 88, "Child missed durable boundary.")
      if step == "conflict" {
        let path = root.appendingPathComponent("a")
        try Data("outside".utf8).write(to: path, options: .atomic)
        var st = stat()
        try ensureStudio(lstat(root.path, &st) == 0)
        let txn = try SaveTransaction(root: root, identity: st.st_ino)
        for _ in 0..<2 {
          var rejected = false
          do { try txn.recover() } catch { rejected = true }
          try ensureStudio(rejected && fm.fileExists(atPath: txn.journal.path))
          try ensureStudio(try Data(contentsOf: path) == Data("outside".utf8))
          try ensureStudio(try SourceFile.read("b", in: root).bytes == Data("before".utf8))
          let backups = try fm.contentsOfDirectory(atPath: txn.journal.path).filter {
            $0.hasSuffix(".original")
          }
          try ensureStudio(backups.count == 2)
          for backup in backups {
            try ensureStudio(
              try SourceFile.read(backup, in: txn.journal).bytes == Data("before".utf8))
          }
        }
        // A synthetic project has no external owner to reconcile the retained copies.
        try fm.removeItem(at: txn.journal)
        print("Preserved external change and both originals on two restarts")
        continue
      }
      for _ in 0..<2 {
        var st = stat()
        try ensureStudio(lstat(root.path, &st) == 0)
        let txn = try SaveTransaction(root: root, identity: st.st_ino)
        try txn.recover()
        for file in ["a", "b"] {
          try ensureStudio(
            try SourceFile.read(file, in: root).bytes
              == Data((step == "commit" ? "after" : "before").utf8))
        }
        let settings = try? SourceFile.read(settingsFile, in: root).bytes
        try ensureStudio(settings == (step == "commit" ? Data("settings".utf8) : nil))
        try ensureStudio(!fm.fileExists(atPath: txn.journal.path))
      }
      print("Recovered twice at", step)
    }
  }
}
