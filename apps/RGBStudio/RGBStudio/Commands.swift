// SPDX-License-Identifier: MIT
import SwiftUI

@MainActor enum Tools {
    static func locate() throws -> URL {
        let home = FileManager.default.homeDirectoryForCurrentUser
        let defaultCLI = home.appendingPathComponent(".local/bin/rgb")
        let saved = UserDefaults.standard.url(forKey:"RGBExecutable")
        if let url = [saved,defaultCLI].compactMap({$0}).first(where:{FileManager.default.isExecutableFile(atPath:$0.path)}) { return url }
        return try choose()
    }
    static func choose() throws -> URL {
        let panel = NSOpenPanel()
        panel.message = "Choose a trusted installation of the RGB command. Opening a project does not run it."
        panel.prompt = "Use RGB"
        guard panel.runModal() == .OK,let url=panel.url,FileManager.default.isExecutableFile(atPath:url.path)
        else { throw StudioError("RGB is unavailable. Choose an installation in the Game menu.") }
        UserDefaults.standard.set(url,forKey:"RGBExecutable")
        return url
    }
}

extension Project {
    func command(_ args:[String],setup:Bool=false) {
        guard !busy else {return}
        handle {
            if !setup {
                try ensureStudio(!inspection,"Use Try on a reviewed source proposal for inspection builds.")
                if dirty {
                    let dialog=NSAlert()
                    dialog.messageText="Save before running \(args[0])?"
                    dialog.addButton(withTitle:"Save and Continue")
                    dialog.addButton(withTitle:"Cancel")
                    guard dialog.runModal() == .alertFirstButtonReturn else {return}
                    try save()
                }
                try verifyDisk()
                if !trusted {
                    let dialog=NSAlert()
                    dialog.messageText="Trust this project's build scripts?"
                    dialog.informativeText="Play, Test and Measure execute local code from \(root.path). Only continue if you trust this project."
                    dialog.addButton(withTitle:"Trust for This Window")
                    dialog.addButton(withTitle:"Cancel")
                    guard dialog.runModal() == .alertFirstButtonReturn else {return}
                    trusted=true
                }
            }
            let cli=try Tools.locate()
            let dir = setup ? nil : root
            let submitted=revision
            busy=true
            status="Running rgb "+args.joined(separator:" ")+"…"
            Task {
                defer{busy=false}
                do {
                    let result=try await Task.detached {
                        try Run.execute(cli,args,directory:dir,limit:2_097_152,timeout:600,showErrors:args.first != "stats")
                    }.value
                    let output=String(decoding:result,as:UTF8.self)
                    buildLog=String(output.suffix(8000))
                    if args.first=="stats" {
                        try ensureStudio(CartridgeReport.read(result) != nil,"Unsupported statistics report. Check the RGB version.")
                        previousMeasurement=measurement
                        measurement=result
                        measuredRevision=submitted
                        includeBudget=false
                        section = .budget
                    }
                    status="\(args[0].capitalized) finished · saved revision \(submitted)" + (submitted != revision ? " · newer draft open" : "")
                }catch{
                    buildLog=error.localizedDescription
                    status="\(args[0].capitalized) failed · see diagnostics. Check Game → Configure Tools."
                    showLog=true
                }
            }
        }
    }
}

extension StudioApp {
    @objc func createGame() {
        attempt {
            let cli=try Tools.locate()
            let panel=NSSavePanel()
            panel.title="New RGB Game"
            panel.nameFieldStringValue="my-game"
            let choice=NSPopUpButton(frame:NSRect(x:0,y:0,width:260,height:32))
            choice.addItems(withTitles:["blank","relay","guards","layers","platformer","top-down","dungeon"])
            choice.setAccessibilityLabel("Template")
            panel.accessoryView=choice
            guard panel.runModal() == .OK,let url=panel.url,let template=choice.titleOfSelectedItem else { return }
            try ensureStudio(!FileManager.default.fileExists(atPath:url.path),"Choose a new folder.")
            Task {
                do {
                    _ = try await Task.detached { try Run.execute(cli,["new","--template",template,url.path],showErrors:true) }.value
                    _ = try show(url)
                } catch { NSAlert(error:error).runModal() }
            }
        }
    }
    @objc func selectTools(){ attempt { _=try Tools.choose(); active?.command(["doctor","--json"],setup:true) } }
    @objc func setupTools(){ active?.command(["setup"],setup:true) }
    @objc func testGame(){ active?.command(["test"]) }
    @objc func playGame(){ active?.command(["play"]) }
    @objc func measure(){ active?.command(["stats","--frames","300","--json"]) }
    func installGameMenu(_ menu:NSMenu) {
        for (title,action,key) in [("Play in RGB Pocket",#selector(playGame),"r"),("Test",#selector(testGame),"t"),
                                   ("Measure Cartridge",#selector(measure),"m"),("Configure Tools…",#selector(selectTools),""),
                                   ("Run RGB Setup",#selector(setupTools),"")] {
            menu.addItem(withTitle:title,action:action,keyEquivalent:key).target=self
        }
    }
}
