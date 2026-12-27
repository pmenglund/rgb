import SwiftUI

extension Color {
  fileprivate init(_ hex: UInt32) {
    self.init(
      red: Double(hex >> 16) / 255, green: Double((hex >> 8) & 255) / 255,
      blue: Double(hex & 255) / 255)
  }
}

struct LCDLayout {
  let size: CGSize
  let origin: CGPoint
  let faceOffset: CGFloat
  init(enclosure: CGSize, scale: CGFloat) {
    let u = min(enclosure.width / 400, enclosure.height / 680)
    // AppKit's traffic lights stay the same size as the handheld shrinks.
    // Shift the entire face by whole backing pixels, leaving the shell in place.
    faceOffset = max(0, ceil((32 - 20 * u) * scale) / scale)
    let zoom = max(1, floor(320 * u * scale / 160))
    size = CGSize(width: 160 * zoom / scale, height: 144 * zoom / scale)
    origin = CGPoint(
      x: ((enclosure.width - size.width) * scale / 2).rounded() / scale,
      y: ((192 * u - size.height / 2) * scale).rounded() / scale)
  }
}

// SwiftUI draws the keycaps. Native buttons handle mouse capture, keyboard
// focus and VoiceOver activation, including a release outside the window.
final class KeyButton: NSButton {
  weak var player: Player?
  var keyID: ButtonID = .a
  override var mouseDownCanMoveWindow: Bool { false }
  override var acceptsFirstResponder: Bool { isEnabled }
  override func keyDown(with event: NSEvent) {
    if [49, 36, 76].contains(event.keyCode) {
      if !event.isARepeat { activateKey() }
    } else {
      super.keyDown(with: event)
    }
  }
  override func mouseDown(with event: NSEvent) { player?.input(keyID, down: true) }
  override func mouseDragged(with event: NSEvent) {
    player?.input(keyID, down: bounds.contains(convert(event.locationInWindow, from: nil)))
  }
  override func mouseUp(with event: NSEvent) { player?.input(keyID, down: false) }
  @objc func activateKey() { player?.activate(keyID) }
  override func accessibilityPerformPress() -> Bool {
    guard isEnabled else { return false }
    activateKey()
    return true
  }
}

private struct KeySurface: NSViewRepresentable {
  let id: ButtonID
  @ObservedObject var player: Player
  func makeNSView(context: Context) -> KeyButton {
    let key = KeyButton()
    key.keyID = id
    key.player = player
    key.title = ""
    key.isBordered = false
    key.setAccessibilityLabel(id.label)
    key.setAccessibilityRole(.button)
    key.toolTip = "\(id.label) · \(id.key)"
    key.target = key
    key.action = #selector(KeyButton.activateKey)
    return key
  }
  func updateNSView(_ key: KeyButton, context: Context) {
    key.isEnabled = player.manual && player.running
    key.setAccessibilityValue(player.effective & id.mask != 0 ? "Pressed" : "Released")
  }
}

// Only this leaf observes the picture. The enclosure, controls, accessibility
// values and status label update independently on Player state changes.
private struct GameScreen: View {
  @ObservedObject var picture: LCDPicture
  let showOpen: Bool
  let unit: CGFloat

  var body: some View {
    if let image = picture.image {
      Canvas { context, size in
        context.withCGContext { cg in
          cg.interpolationQuality = .none
          cg.setShouldAntialias(false)
          cg.translateBy(x: 0, y: size.height)
          cg.scaleBy(x: 1, y: -1)
          cg.draw(image, in: CGRect(origin: .zero, size: size))
        }
      }
    } else {
      ZStack {
        Color(0xb7c6a1)
        if showOpen {
          Button("Open Cartridge…") { (NSApp.delegate as? AppDelegate)?.openROM() }
            .buttonStyle(.plain).font(.system(size: 16 * unit, weight: .bold, design: .monospaced))
            .foregroundStyle(Color(0x24392c)).accessibilityHint("Choose a local Game Boy ROM")
        }
      }
    }
  }
}

struct Handheld: View {
  @ObservedObject var player: Player
  @Environment(\.displayScale) private var scale

  var body: some View {
    GeometryReader { bounds in
      let u = min(bounds.size.width / 400, bounds.size.height / 680)
      let lcd = LCDLayout(enclosure: bounds.size, scale: scale)
      ZStack(alignment: .topLeading) {
        shell(u)
        ZStack(alignment: .topLeading) {
          display(u, lcd)
          branding(u)
          pad(u)
          face(.b, 264, 487, u)
          face(.a, 338, 451, u)
          option(.select, 156, u)
          option(.start, 231, u)
          speaker(u)
        }
        .offset(y: lcd.faceOffset)
      }
      .frame(width: bounds.size.width, height: bounds.size.height, alignment: .topLeading)
    }
  }

  private func shell(_ u: CGFloat) -> some View {
    let rim = min(u, 1)
    let topRadius = min(26 * u, 22)
    let shape = UnevenRoundedRectangle(
      topLeadingRadius: topRadius, bottomLeadingRadius: 35 * u,
      bottomTrailingRadius: 78 * u, topTrailingRadius: topRadius)
    return shape.fill(
      LinearGradient(
        colors: [Color(0xf8ebcd), Color(0xe7d4a8), Color(0xd5bb8c)],
        startPoint: .topLeading, endPoint: .bottomTrailing)
    )
    .overlay(shape.strokeBorder(Color(0xad8f62), lineWidth: 2 * rim))
    .overlay(shape.inset(by: 4 * rim).stroke(Color.white.opacity(0.52), lineWidth: 2 * rim))
    .shadow(color: Color.black.opacity(0.23), radius: 2 * u, y: 3 * u)
  }

  @ViewBuilder private func display(_ u: CGFloat, _ lcd: LCDLayout) -> some View {
    RoundedRectangle(cornerRadius: 20 * u)
      .fill(
        LinearGradient(
          colors: [Color(0x304140), Color(0x172627)], startPoint: .top, endPoint: .bottom)
      )
      .overlay(
        RoundedRectangle(cornerRadius: 20 * u).strokeBorder(Color(0x0e1819), lineWidth: 3 * u)
      )
      .shadow(color: .white.opacity(0.8), radius: 1 * u, y: 2 * u)
      .frame(width: 358 * u, height: 348 * u).offset(x: 21 * u, y: 20 * u)
    RoundedRectangle(cornerRadius: 5 * u).fill(Color(0x0d1717))
      .frame(width: lcd.size.width + 12 * u, height: lcd.size.height + 12 * u)
      .offset(x: lcd.origin.x - 6 * u, y: lcd.origin.y - 6 * u)
    GameScreen(picture: player.lcd, showOpen: player.game == nil, unit: u)
      .frame(width: lcd.size.width, height: lcd.size.height)
      .contentShape(Rectangle())
      .overlay {
        if !player.running {
          PocketOutline(model: player.inspector, game: player.inspectedGame, frame: player.frame)
        }
      }
      .onTapGesture { location in
        if !player.running, let pixel = Capture.pixel(location, in: lcd.size) {
          player.inspector.open(player, point:pixel)
        }
      }
      .offset(x: lcd.origin.x, y: lcd.origin.y)
      .accessibilityElement(children: .contain)
      .accessibilityLabel("Game screen")
    Circle().fill(player.running ? Color(0x98f39b) : Color(0x71817a))
      .frame(width: 7 * u, height: 7 * u).offset(x: 42 * u, y: 32 * u)
    Text(player.stateLabel.uppercased()).font(.system(size: 9 * u, weight: .bold)).tracking(1 * u)
      .foregroundStyle(Color(0xd2ddd1)).offset(x: 54 * u, y: 30 * u)
      .accessibilityLabel("Console status").accessibilityValue(player.stateLabel)
  }

  private func branding(_ u: CGFloat) -> some View {
    HStack(spacing: 5 * u) {
      ForEach([UInt32(0xee664a), 0x318475, 0x4574a3], id: \.self) { color in
        RoundedRectangle(cornerRadius: 2 * u).fill(Color(color)).frame(width: 9 * u, height: 18 * u)
      }
      Text("RGB").font(.system(size: 24 * u, weight: .black, design: .rounded))
      Text("POCKET").font(.system(size: 13 * u, weight: .heavy, design: .monospaced)).tracking(
        2 * u)
    }
    .foregroundStyle(Color(0x273c3a)).offset(x: 33 * u, y: 381 * u)
  }

  @ViewBuilder private func control<Label: View>(
    _ id: ButtonID, _ x: CGFloat, _ y: CGFloat,
    _ w: CGFloat, _ h: CGFloat, _ u: CGFloat,
    @ViewBuilder label: (Bool) -> Label
  ) -> some View {
    let pressed = player.effective & id.mask != 0
    label(pressed)
      .frame(width: w * u, height: h * u)
      .accessibilityHidden(true)
      .overlay { KeySurface(id: id, player: player) }
      .position(x: x * u, y: y * u)
  }

  @ViewBuilder private func pad(_ u: CGFloat) -> some View {
    Circle().fill(Color(0xba9f70).opacity(0.45)).frame(width: 152 * u, height: 152 * u)
      .position(x: 105 * u, y: 481 * u)
    ForEach([false, true], id: \.self) { vertical in
      RoundedRectangle(cornerRadius: 7 * u).fill(Color(0x263635))
        .frame(width: (vertical ? 47 : 136) * u, height: (vertical ? 136 : 47) * u)
        .shadow(color: .black.opacity(0.55), radius: 2 * u, y: 3 * u)
        .position(x: 105 * u, y: 481 * u)
    }
    Circle().fill(Color(0x182828)).frame(width: 30 * u, height: 30 * u).position(
      x: 105 * u, y: 481 * u)
    ForEach([ButtonID.left, .right, .up, .down], id: \.self) { id in
      let dx: CGFloat = id == .left ? -45 : id == .right ? 45 : 0
      let dy: CGFloat = id == .up ? -45 : id == .down ? 45 : 0
      control(id, 105 + dx, 481 + dy, 46, 46, u) { pressed in
        Image(systemName: "arrowtriangle.\(id.label.lowercased()).fill")
          .font(.system(size: 15 * u)).foregroundStyle(pressed ? Color(0xffce80) : Color(0x74847b))
          .offset(y: pressed ? 3 * u : 0)
      }
    }
  }

  private func face(_ id: ButtonID, _ x: CGFloat, _ y: CGFloat, _ u: CGFloat) -> some View {
    control(id, x, y, 74, 74, u) { pressed in
      ZStack {
        Circle().fill(Color(0x9d825d))
        Circle().fill(Color(0x813734)).padding(4 * u)
        Circle().fill(pressed ? Color(0xad4434) : Color(0xe65a42))
          .overlay(Circle().strokeBorder(Color.white.opacity(0.22), lineWidth: 2 * u))
          .padding(5 * u).offset(y: pressed ? 1 * u : -4 * u)
        Text(id.label).font(.system(size: 24 * u, weight: .black, design: .rounded))
          .foregroundStyle(Color(0xffe6c9)).offset(y: pressed ? 1 * u : -4 * u)
      }
    }
  }

  @ViewBuilder private func option(_ id: ButtonID, _ x: CGFloat, _ u: CGFloat) -> some View {
    control(id, x, 579, 66, 42, u) { pressed in
      Capsule().fill(pressed ? Color(0x172c2b) : Color(0x45605a))
        .frame(width: 54 * u, height: 17 * u)
        .shadow(color: .black.opacity(0.45), radius: 1 * u, y: pressed ? 0 : 3 * u)
        .offset(y: pressed ? 3 * u : 0)
    }
    Text(id.label.uppercased()).font(.system(size: 10 * u, weight: .bold)).tracking(u)
      .foregroundStyle(Color(0x463d2d)).position(x: x * u, y: 606 * u).accessibilityHidden(true)
  }

  private func speaker(_ u: CGFloat) -> some View {
    HStack(spacing: 7 * u) {
      ForEach(0..<6) { _ in
        Capsule().fill(Color(0x725f48)).frame(width: 5 * u, height: 44 * u)
      }
    }.rotationEffect(.degrees(-30)).position(x: 331 * u, y: 603 * u).accessibilityHidden(true)
  }
}
