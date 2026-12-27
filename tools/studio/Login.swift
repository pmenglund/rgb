// SPDX-License-Identifier: MIT
import Foundation

// Opt-in local check. This binary has no turn submission path.
@main struct Login {
  static func main() async {
    do {
      _ = try await CodexConnection().check()
      print("Verified the ChatGPT login and isolated Codex session. No model input sent.")
    } catch {
      print((error as? StudioError)?.message ?? CodexConnection.unavailable)
      exit(1)
    }
  }
}
