import AVFoundation
import AudioToolbox
import Foundation

/// Feed the system mixer on the main queue. The real-time render thread never
/// waits on the Rust worker or accesses a game token. AVAudioPlayerNode outputs
/// silence on underrun and the mixer resamples for the selected output device.
@MainActor
final class PocketAudio {
  private var engine: AVAudioEngine?
  private var player: AVAudioPlayerNode?
  private var queued = 0
  private var generation: UInt64 = 0
  private var retryAfter: TimeInterval = 0
  private let rate = Int(rp_audio_hz())

  static func buffer(_ samples: [Int16]) -> AVAudioPCMBuffer? {
    guard samples.count >= 2, samples.count.isMultiple(of: 2),
      let format = AVAudioFormat(standardFormatWithSampleRate: Double(rp_audio_hz()), channels: 2),
      let pcm = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: UInt32(samples.count / 2)),
      let channels = pcm.floatChannelData
    else { return nil }
    pcm.frameLength = pcm.frameCapacity
    for i in 0..<Int(pcm.frameLength) {
      channels[0][i] = Float(samples[2 * i]) / 32768
      channels[1][i] = Float(samples[2 * i + 1]) / 32768
    }
    return pcm
  }

  // Without access to the system component registry, AVAudioPlayerNode
  // construction raises an Objective-C exception before engine.start().
  static var mixerAvailable: Bool {
    var mixer = AudioComponentDescription(
      componentType: kAudioUnitType_Mixer, componentSubType: kAudioUnitSubType_MultiChannelMixer,
      componentManufacturer: kAudioUnitManufacturer_Apple, componentFlags: 0, componentFlagsMask: 0)
    return AudioComponentFindNext(nil, &mixer) != nil
  }

  static func connect(_ node: AVAudioPlayerNode, to engine: AVAudioEngine, format: AVAudioFormat)
    throws
  {
    engine.attach(node)
    #if compiler(>=6.4)
      if #available(macOS 27, *) {
        try engine.connectNode(node, to: engine.mainMixerNode, format: format)
      } else {
        engine.connect(node, to: engine.mainMixerNode, format: format)
      }
    #else
      engine.connect(node, to: engine.mainMixerNode, format: format)
    #endif
  }

  static func play(_ node: AVAudioPlayerNode) throws {
    #if compiler(>=6.4)
      if #available(macOS 27, *) {
        try node.playAudio()
      } else {
        node.play()
      }
    #else
      node.play()
    #endif
  }

  func prepare(_ engine: AVAudioEngine, format: AVAudioFormat) throws {
    let player = AVAudioPlayerNode()
    try Self.connect(player, to: engine, format: format)
    self.engine = engine
    self.player = player
  }

  private func start(_ format: AVAudioFormat) {
    let now = ProcessInfo.processInfo.systemUptime
    guard now >= retryAfter else { return }
    retryAfter = now + 2
    guard Self.mixerAvailable else { return }
    let engine = AVAudioEngine()
    let output = engine.outputNode.outputFormat(forBus: 0)
    guard output.channelCount > 0, output.sampleRate > 0 else { return }
    do {
      try prepare(engine, format: format)
      try engine.start()
      retryAfter = 0
    } catch {
      stop()
      // A disconnected device must not stop gameplay. Retry after a short delay.
      NSLog("RGB Pocket audio unavailable: %@", error.localizedDescription)
    }
  }

  func enqueue(_ samples: [Int16], final: Bool = false) {
    guard !samples.isEmpty || (final && player != nil) else { return }
    // AVAudioEngine stops on a device configuration change. Recreate the
    // graph for the new device and discard completions from the old graph.
    if engine?.isRunning == false { stop() }
    // If the previous poll consumed the last samples before verification
    // finished, one silent frame acts as a completion marker after them.
    guard player != nil || samples.contains(where: { $0 != 0 }),
      let buffer = Self.buffer(samples.isEmpty ? [0, 0] : samples)
    else { return }
    if player == nil { start(buffer.format) }
    guard let player else { return }
    let count = Int(buffer.frameLength)
    // Discard a backlog rather than playing sound from an earlier scene.
    if !final && queued + count > rate / 10 {
      generation &+= 1
      player.stop()
      queued = 0
    }
    let ticket = generation
    queued += count
    let callback: AVAudioPlayerNodeCompletionCallbackType = final ? .dataPlayedBack : .dataConsumed
    player.scheduleBuffer(buffer, completionCallbackType: callback) { [weak self] _ in
      DispatchQueue.main.async { [weak self] in
        guard let self, ticket == self.generation else { return }
        if final { self.stop() } else { self.queued -= count }
      }
    }
    // Two video frames of headroom absorb display timer jitter.
    if !player.isPlaying && (final || queued >= rate / 30) {
      do {
        try Self.play(player)
      } catch {
        stop()
        retryAfter = ProcessInfo.processInfo.systemUptime + 2
        NSLog("RGB Pocket playback interrupted: %@", error.localizedDescription)
      }
    }
  }

  func stop() {
    guard let player else { return }
    generation &+= 1
    player.stop()
    engine?.stop()
    self.player = nil
    engine = nil
    queued = 0
  }
}
