// SPDX-License-Identifier: MIT
import SwiftUI

let guardFile = "assets/guards.txt"

struct GuardRules {
    var values:[Int]
    init(_ data:Data) throws {
        values = String(decoding:data,as:UTF8.self).compactMap(\.wholeNumberValue)
        try ensureStudio(data.count==10 && data.last==10 && values.count==9 &&
            (1...4).contains(values[0]) && values[1...4].allSatisfy{(0...4).contains($0)} &&
            values[5...8].allSatisfy{(0...1).contains($0)},"Invalid guard property data.")
    }
    var data:Data { Data((values.map(String.init).joined()+"\n").utf8) }
    var speeds:[Int] { values[1...4].map{$0==0 ? values[0]:$0} }
    func linked(_ selection:Set<Int>) throws -> Self {
        try ensureStudio(selection.count==3 && selection.allSatisfy{(0..<4).contains($0)},"Choose three guards and the chest.")
        var copy = self
        for i in 0..<4 { copy.values[i+5] = selection.contains(i) ? 1:0 }
        return copy
    }
}

struct GuardInspector:View {
    @ObservedObject var project:Project
    let rules:GuardRules
    let labels = ["A","B","C","D"]
    @State private var group = Set<Int>()
    @State private var chest=false
    @State private var pin:String?
    func set(_ ids:[Int],_ value:Int) {
        project.handle {
            var updated=rules
            for i in ids {updated.values[i]=value}
            _ = try GuardRules(updated.data)
            try project.apply(project.change("Change guard speeds",[guardFile:updated.data]))
        }
    }
    func link(_ ask:Bool) {
        project.handle {
            let selected = group
            let names=selected.sorted().map{labels[$0]}.joined(separator:", ")
            let updated=try rules.linked(selected)
            let change=try project.change("Connect guards to chest",[guardFile:updated.data],
                details:"Only \(names) count toward the unlock. Room::defeat plays one chime on the last selected defeat. Other speeds and events stay unchanged.")
            if ask {
                var e=Evidence(title:"Guards \(names) → Chest",facts:change.description)
                e.change="Return LINK to approve only the listed guard links. If another resource is needed, describe the reason instead."
                e.receive={ [weak project] response in
                    try ensureStudio(response.trimmingCharacters(in:.whitespacesAndNewlines)=="LINK","Additional resources require another review.")
                    try ensureStudio(project?.revision==change.revision)
                    project?.pending=change
                }
                project.evidence=project.withBudget(e)
            } else { project.pending=change }
        }
    }
    var body:some View {
        VStack(alignment:.leading,spacing:10){
            Text("Guard properties").font(.headline)
            Stepper("Default speed \(rules.values[0])",value:Binding(get:{rules.values[0]},set:{set([0],$0)}),in:1...4)
            ForEach(0..<4,id:\.self) { i in
                Toggle("\(labels[i]) · \(rules.speeds[i]) \(rules.values[i+1]==0 ? "inherited":"override")",
                       isOn:Binding(get:{ group.contains(i) },set:{ on in
                           if on {group.insert(i)} else {group.remove(i)}
                       }))
            }
            if !group.isEmpty {
                let common = Set(group.map{rules.speeds[$0]})
                Text(common.count==1 ? "Speed \(common.first ?? 0)" : "Speed · Mixed")
                HStack {
                    ForEach(1...4,id:\.self){ n in Button(String(n)){set(group.map{$0+1},n)} }
                    Button("Reset"){set(group.map{$0+1},0)}
                }
                Button("Pin Speeds"){pin=group.sorted().map{"\(labels[$0]) · \(rules.speeds[$0])"}.joined(separator:"   ")}
            }
            if let pin {Label(pin,systemImage:"pin")}
            Toggle("Chest",isOn:$chest)
            HStack {
                Button("Link"){link(false)}
                Button("Ask Codex…"){link(true)}
            }.disabled(group.count != 3 || !chest)
            Text("Events").bold()
            ForEach(["new","step","defeat","draw"],id:\.self) { event in
                Button("Room::\(event)") {
                    project.source="src/game.rs"
                    project.selectedLink=SourceLink(file:project.source,symbol:"Room::"+event,anchor:"fn "+event+"(")
                    project.section = .code
                }.buttonStyle(.link)
            }
        }
    }
}
