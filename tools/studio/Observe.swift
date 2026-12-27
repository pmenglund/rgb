// SPDX-License-Identifier: MIT
import Foundation

@main
struct Observe {
    static func main() throws {
        let builds = URL(fileURLWithPath:CommandLine.arguments[1])
        var pictures = [[UInt8]]()
        var causes = Set<Bool>()
        for root in try FileManager.default.contentsOfDirectory(at:builds, includingPropertiesForKeys:nil) {
            var game: UInt64 = 0
            let rom = root.appendingPathComponent("game.gb")
            try ensureStudio(rp_open(rom.path,root.path+"/game.inspect.json",nil,&game)==0)
            defer { _ = rp_close(game) }
            func observe(_ n: UInt64) throws -> Capture {
                var pixels = [UInt8](repeating:0,count:160*144*3)
                var json = [UInt8](repeating:0,count:65536)
                var count = 0
                let status = rp_observe(game,n,&pixels,160*144*3,&json,65536,&count)
                try ensureStudio(status==0, "Frame \(n) unavailable (\(status))")
                let data = Data(json.prefix(count))
                let metadata = try JSONDecoder().decode(Observation.self,from:data)
                let raw = String(decoding:data,as:UTF8.self)
                try ensureStudio(!raw.contains("save") && !raw.contains("memory") && !raw.contains("cpu"))
                return Capture(state:metadata,rgb:Data(pixels))
            }
            var transition: Capture?
            for n in 1...56 {
                var key: UInt8 = 0
                switch n-2 {
                case 4...8,28...32,36...40,44...48: key = 1
                case 12...16: key = 8
                case 20...24: key = 4
                default: break
                }
                try ensureStudio(rp_input(game,key)==0 && rp_step(game)==0)
                let frame = try observe(UInt64(n))
                if transition == nil && frame.state.field("door.open")?.value == 1 { transition = frame }
            }
            guard let frame = transition else { throw StudioError("Door never opened") }
            let s = frame.state
            let repeated = try observe(s.frame)
            try ensureStudio(repeated.rgb == frame.rgb && s.run == repeated.state.run)
            let map = try BuildMap(authorized: root,for:s)
            guard let door = map.targets.first(where:{$0.id=="door"}) else { throw StudioError("Door missing") }
            try ensureStudio(door.bounds(s)==CGRect(x:72,y:64,width:8,height:8))
            let excerpts = try door.links.map(map.excerpt)
            causes.insert(excerpts.last?.contains("let count = 2;") == true)
            pictures.append(Array(frame.rgb))
            print("Verified",s.rom,s.frame,s.game.game_update ?? -1,frame.rgb.fingerprint)
            let last = try observe(56)
            try ensureStudio(last.state.field("player.x")?.value == 10, "Missing crossing")
            if CommandLine.arguments.count == 3 {
                let checkpoints = [s.frame-1,s.frame,56]
                let out = URL(fileURLWithPath:CommandLine.arguments[2]).appendingPathComponent(s.rom)
                try ensureStudio(rp_export_replay(game,out.path,checkpoints,3)==0)
            }
        }
        try ensureStudio(causes.count==2 && pictures.count==2)
        let changed = Set(pictures[0].indices.filter{pictures[0][$0] != pictures[1][$0]}.map{$0/3})
        try ensureStudio(changed.count == 34 && changed.allSatisfy{(72..<80).contains($0%160) && (64..<72).contains($0/160)})
    }
}
