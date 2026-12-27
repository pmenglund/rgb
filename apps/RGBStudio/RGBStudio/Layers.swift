// SPDX-License-Identifier: MIT
import SwiftUI

let collisionFile = "assets/collision.txt"

struct Presets: Codable {
    var version=1
    var brush=[[0,0],[0,-1],[1,0]]
    var terrainLocked=false
    var actorsLocked=false
    var collisionLocked=true
}

enum ConnectedWall {
    static func resolve(rows:[String],cells:Set<Int>,remove:Bool) throws -> [[Int]] {
        var values = rows.joined().compactMap{Int(String($0),radix:32)}
        try ensureStudio(values.count==360 && !cells.isEmpty && cells.allSatisfy{ (1...18).contains($0%20) && (1...16).contains($0/20) },
                         "Keep the brush inside the border.")
        let original=values
        for i in cells { values[i] = remove ? 0:16 }
        let offsets=[-20,1,20,-1]
        let touched=cells.union(cells.flatMap{i in offsets.map{i+$0}})
        for i in touched where values[i]>=16 {
            var mask=0
            for (bit,d) in offsets.enumerated() where values.indices.contains(i+d) && values[i+d]>=16 {
                mask |= 1<<bit
            }
            values[i]=16+mask
        }
        return touched.sorted().filter{values[$0] != original[$0]}.map{[$0,values[$0]]}
    }
}

extension Project {
    var settings:Presets {
        guard let data=files[settingsFile],let props=try? JSONDecoder().decode(Presets.self,from:data),
              props.version==1,props.brush.count<=360,
              props.brush.allSatisfy({$0.count==2 && (-20...20).contains($0[0]) && (-18...18).contains($0[1])}) else {return Presets()}
        return props
    }
    func updateSettings(_ block:(inout Presets)->Void) {
        handle {
            var p=settings
            block(&p)
            try apply(change("Update brushes and locks",[settingsFile:try JSONEncoder().encode(p)]))
        }
    }
    func stamp(remove:Bool) throws -> ChangeSet {
        try ensureStudio(!settings.terrainLocked && !locked,"Terrain is locked.")
        guard let roomData=level else {throw StudioError("Choose a room.")}
        var cells=Set<Int>()
        for d in remove ? [[0,0]] : settings.brush {
            let x=cell%20+d[0], y=cell/20+d[1]
            try ensureStudio((1...18).contains(x) && (1...16).contains(y),"Brush extends outside the room.")
            cells.insert(y*20+x)
        }
        let changes=try ConnectedWall.resolve(rows:roomData.rows,cells:cells,remove:remove)
        let labels=changes.map{ "(\($0[0]%20), \($0[0]/20)) → \($0[1])" }
        return try asset(worldFile,"terrain",["points":changes],title:remove ? "Remove wall":"Stamp brush",description:labels.joined(separator:"  "))
    }
    func collision() throws -> ChangeSet {
        try ensureStudio(!settings.collisionLocked,"Collision is locked.")
        guard var bytes=files[collisionFile],bytes.count==721,(0...1).contains(room),(0..<360).contains(cell) else { throw StudioError("Invalid mask.") }
        let i=room*360+cell
        try ensureStudio((1...18).contains(cell%20) && (1...16).contains(cell/20),"Keep the boundary solid.")
        bytes[i]=bytes[i]==49 ? 48:49
        return try change("Toggle collision",[collisionFile:bytes])
    }
    func paths()->String {
        guard let level else {return "Unknown"}
        var walls=Set<Int>()
        if let data=files[collisionFile],data.count==721,room<2 {
            walls=Set((0..<360).filter{data[room*360+$0]==49})
        } else {
            walls=Set(level.rows.joined().enumerated().compactMap{ ["1","7"].contains(String($0.element)) ? $0.offset:nil })
        }
        guard !walls.contains(cell) else {return "Solid tile"}
        var queue=[cell],seen:Set<Int>=[cell]
        while let i=queue.popLast() {
            for n in [i-20,i+20,i-1,i+1] where (0..<360).contains(n) && abs(n%20-i%20)<=1 && !walls.contains(n) && seen.insert(n).inserted { queue.append(n) }
        }
        return "\(seen.count) reachable tiles"
    }
}

struct LayerInspector:View {
    @ObservedObject var p:Project
    @State private var destination = 0
    @State private var kind="door"
    @State private var group=Set<Int>()
    func flag(_ key:WritableKeyPath<Presets,Bool>) -> Binding<Bool> {
        Binding(get:{p.settings[keyPath:key]},set:{value in p.updateSettings{$0[keyPath:key]=value}})
    }
    var body:some View {
        VStack(alignment:.leading,spacing:10) {
            Text("Layers").font(.headline)
            Toggle("Show terrain",isOn:$p.terrainVisible)
            Toggle("Lock terrain",isOn:flag(\.terrainLocked))
            Toggle("Show collision",isOn:$p.collisionVisible)
            Toggle("Lock collision",isOn:flag(\.collisionLocked))
            Toggle("Lock actors",isOn:flag(\.actorsLocked))
            Text("(\(p.cell%20), \(p.cell/20)) · "+p.paths()).font(.caption)
            Button("Toggle Solid") { p.handle{ try p.apply(p.collision()) } }.disabled(p.settings.collisionLocked)
            Divider()
            Text("Connected wall brush").font(.headline)
            HStack {
                Button("Add Cell"){ group.insert(p.cell) }
                Button("Save \(group.count)"){ let anchor=p.cell
                    p.updateSettings{ $0.brush=group.sorted().map{[$0%20-anchor%20,$0/20-anchor/20]} }
                    group=[]
                }.disabled(group.isEmpty)
            }
            HStack {
                Button("Stamp…"){ p.handle {p.pending=try p.stamp(remove:false)} }
                Button("Erase…"){ p.handle {p.pending=try p.stamp(remove:true)} }
            }.disabled(p.settings.terrainLocked)
            Divider()
            Picker("Place",selection:$kind) {Text("Door").tag("door");Text("Trigger").tag("switch");Text("Actor").tag("npc")}
            if kind=="door",let w=p.world {
                Picker("Link",selection:$destination) {
                    ForEach(w.rooms.indices,id:\.self){i in Text(w.rooms[i].name ?? "Room").tag(i)}
                }
            }
            HStack {
                Button("Place") {
                    p.handle {
                        guard let w=p.world,w.rooms.indices.contains(destination) else {return}
                        let object:[String:Any]=["kind":kind,"x":p.cell%20,"y":p.cell/20,"tile":kind=="door" ? 8 : kind=="switch" ? 10:14,
                          "need":0,"give":kind=="switch" ? 1:0,"target":kind=="door" ? (w.rooms[destination].name ?? ""):"","text":"","locked":""]
                        try p.apply(p.asset(worldFile,"place",["object":object],title:"Place "+kind,description:"Selected cell"))
                    }
                }
                Button("Remove") {
                    p.handle { try p.apply(p.asset(worldFile,"remove",["slot":p.slot],title:"Remove object",description:"Selected placement")); p.slot = -1 }
                }.disabled(p.actor==nil)
            }.disabled(p.settings.actorsLocked)
        }
    }
}

struct AnimationPanel:View {
    @ObservedObject var p:Project
    let world:World
    var body:some View {
        Toggle("Onion skin",isOn:$p.guides)
        TimelineView(.animation(minimumInterval:1.0/30)) { time in
            let index = 32 + (Int(time.date.timeIntervalSinceReferenceDate*60)/max(1,world.ticks))%max(1,min(4,world.frames))
            SpriteImage(colors:world.art[index].compactMap(\.wholeNumberValue)).frame(width:80,height:80)
        }
        Stepper("Walk frames \(world.frames)",value:Binding(get:{world.frames},set:{ update($0,world.ticks) }),in:1...4)
        Stepper("Ticks \(world.ticks)",value:Binding(get:{world.ticks},set:{ update(world.frames,$0) }),in:1...32)
        HStack {ForEach(0..<min(4,max(1,world.frames)),id:\.self){ f in
            Button(String(f+1)){p.tile=32+f}
        }}
    }
    func update(_ frames:Int,_ ticks:Int) {
        p.handle {try p.apply(p.asset(worldFile,"timing",["ticks":ticks,"frames":frames],title:"Adjust walk cycle",description:"Player animation"))}
    }
}
