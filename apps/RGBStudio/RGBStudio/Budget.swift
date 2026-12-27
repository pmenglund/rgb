// SPDX-License-Identifier: MIT
import SwiftUI

struct CartridgeReport: Decodable {
    struct Slot:Decodable,Identifiable {
        let slot,x,y,tile:Int
        var id:Int {slot}
    }
    struct Peak:Decodable {
        let scanline,frame,height:Int
        let contributors:[Slot]
    }
    struct Sample:Decodable {
        let peak:Peak?
        let sprites,line,longest,normal,stretched,sampled_min_sp,background_indices:Int?
    }
    let rom_sha256,mode,route,scenario:String?
    let frames,first_frame,missed,cartridge,sram,static_wram,rom:Int?
    let sample:Sample?
    static func read(_ data:Data?) -> Self? {
        guard let data else {return nil}
        return try? JSONDecoder().decode(Self.self,from:data)
    }
    func matches(_ other:Self)->Bool {
        guard let mode,let route,let frames,let first_frame,
              let sha=rom_sha256,let prev=other.rom_sha256,
              PrivateFiles.validDigest(sha),PrivateFiles.validDigest(prev) else { return false }
        return mode==other.mode && route==other.route && frames==other.frames && first_frame==other.first_frame
    }
    static func label(_ n:Int?)->String {n.map(String.init) ?? "unknown"}
    var warning:Bool { (sample?.line ?? 0)>10 }
    var context:String {
        let r=Self.label
        return """
        \(mode ?? "unknown") · \(scenario ?? route ?? "unknown") · \(r(frames)) periods. Linked fixed ROM \(r(rom))/16384 bytes, static WRAM \(r(static_wram))/8192 bytes. Sampled sprites \(r(sample?.sprites))/40, peak per line \(r(sample?.line))/10, longest \(r(sample?.longest)) cycles. These observations cover only this run.
        """
    }
}

extension Project {
    var template:String {
        if files[collisionFile] != nil { return "Layers" }
        if files[guardFile] != nil { return "Guards" }
        if files[worldFile] != nil { return "Relay format" }
        return files[roomFile] != nil ? "Single room":"Unknown"
    }
    func withBudget(_ packet:Evidence)->Evidence {
        var packet=packet
        if includeBudget, revision==measuredRevision,let report=CartridgeReport.read(measurement) {
            packet.attachments["Cartridge sample"]=report.context
        }
        return packet
    }
}

struct BudgetView:View {
    @ObservedObject var p:Project
    var r:CartridgeReport? {CartridgeReport.read(p.measurement)}
    var previous:CartridgeReport? {CartridgeReport.read(p.previousMeasurement)}
    func row(_ title:String,_ n:Int?,_ limit:Int?=nil,_ unit:String="") -> some View {
        HStack {
            Text(title)
            Spacer()
            Text(CartridgeReport.label(n)+(limit.map{" / \($0)"} ?? "")+" "+unit).monospacedDigit()
        }.accessibilityElement(children:.combine)
    }
    var body:some View {
        ScrollView {
            VStack(alignment:.leading,spacing:12) {
                Text("Cartridge").font(.title.bold())
                if p.inspection {
                    Text("This is a source snapshot. Measure a saved game with a compatible RGB toolchain.")
                } else {
                    HStack {
                        Button("Measure 300 frames"){p.command(["stats","--frames","300","--json"])}
                        ForEach(["smoke","route"],id:\.self){ key in
                            let path="tests/"+key+".json"
                            if FileManager.default.fileExists(atPath:p.root.appendingPathComponent(path).path) {
                                Button("Run "+key){p.command(["stats","--scenario",path,"--json"])}
                            }
                        }
                    }.disabled(p.busy)
                }
                if let r {
                    if p.measuredRevision != p.revision { Label("Older revision · measure again before sharing",systemImage:"clock").foregroundStyle(.orange) }
                    Text(p.template+" · "+(r.mode ?? "unknown")+" · "+(r.scenario ?? r.route ?? "unknown"))
                    Text("ROM "+(r.rom_sha256 ?? "unknown")).font(.caption.monospaced()).textSelection(.enabled)
                    row("First period",r.first_frame)
                    row("Periods sampled",r.frames)
                    row("Periods without picture",r.missed)
                    Divider()
                    Text("Linked sizes and hardware limits").font(.headline)
                    row("Fixed ROM",r.rom,16384,"B")
                    row("Cartridge including padding",r.cartridge,nil,"B")
                    row("Static work RAM",r.static_wram,8192,"B")
                    row("Save RAM",r.sram,nil,"B")
                    Text("DMG · 4 shades per palette. Free space in switched banks is unknown.")
                    Divider()
                    Text("Sampled peaks · this run only").font(.headline)
                    row("Lowest stack pointer",r.sample?.sampled_min_sp,nil,"address")
                    row("Background map indices",r.sample?.background_indices,256)
                    row("Sprites overlapping the screen vertically",r.sample?.sprites,40)
                    row("Sprites on one line",r.sample?.line,10)
                    row("Longest interval",r.sample?.longest,r.sample?.normal,"cycles")
                    row("Intervals over budget",r.sample?.stretched)
                    if r.warning {Label("Scanline limit exceeded. Later slots can disappear.",systemImage:"exclamationmark.triangle.fill").foregroundStyle(.orange)}
                    if let peak=r.sample?.peak {
                        Text("Line \(peak.scanline) · picture \(peak.frame) · \(peak.height) px sprites").font(.headline)
                        ForEach(peak.contributors){ item in
                            HStack {
                                Text("Slot \(item.slot) · (\(item.x), \(item.y))")
                                Spacer()
                                if p.world?.art.indices.contains(item.tile)==true && p.revision==p.measuredRevision && peak.height==8 {
                                    Button("Tile \(item.tile)") {p.tile=item.tile;p.section = .art}
                                } else { Text("Tile \(item.tile) · source unknown") }
                            }
                        }
                    }
                    if let previous {
                        Divider()
                        if r.matches(previous),let current=r.sample?.line,let old=previous.sample?.line {
                            Text("Previous comparable peak \(old) → \(current) sprites per line")
                        } else {Text("No comparable measurement. Match the route, build mode and interval.")}
                    }
                    Toggle("Offer this report in the next Codex review",isOn:$p.includeBudget).disabled(p.measuredRevision != p.revision)
                } else {Text("Measure a saved game to inspect the cartridge and see which sprites share a line.")}
            }.padding(18)
        }
    }
}
