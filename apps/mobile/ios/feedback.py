"""Platform sinks for a one-shot Rust PCM packet. Only installed in private SDK copies."""
ANDROID = """
    private var storyObserver: android.os.FileObserver? = null
    private var storyPlayer: android.media.AudioTrack? = null
    private var generation = 0

    @Suppress("DEPRECATION")
    private fun startStory() {
        val epoch = ++generation
        val dir = java.io.File(filesDir, "story-fx")
        if (!dir.isDirectory && !dir.mkdirs()) return
        val packet = java.io.File(dir, "impact.bin")
        packet.delete()
        storyObserver = object: android.os.FileObserver(dir.absolutePath, android.os.FileObserver.MOVED_TO) {
            override fun onEvent(event: Int, path: String?) {
                if (path != "impact.bin") return
                val data = runCatching {
                    if (packet.length() !in 2L..64000L) return
                    packet.readBytes().also { packet.delete() }
                }.getOrNull() ?: return
                presentations.post {
                    if (generation != epoch || !hasWindowFocus() || data.size < 2) return@post
                    val id = data[0].toInt()
                    val view = window.decorView
                    val haptic = data[1].toInt() == 1 && view.performHapticFeedback(
                        when (id) {
                            4, 6 -> if (android.os.Build.VERSION.SDK_INT >= 30) android.view.HapticFeedbackConstants.CONFIRM else 0
                            5 -> if (android.os.Build.VERSION.SDK_INT >= 30) android.view.HapticFeedbackConstants.REJECT else 0
                            else -> android.view.HapticFeedbackConstants.CLOCK_TICK
                        })
                    val count = data.size - 46
                    android.util.Log.d("InvestCue", "cue=$id pcm=$count haptic=$haptic")
                    if (count <= 0 || getSystemService(android.media.AudioManager::class.java)?.ringerMode != android.media.AudioManager.RINGER_MODE_NORMAL) return@post
                    runCatching {
                        storyPlayer?.release()
                        val track = android.media.AudioTrack.Builder()
                            .setAudioAttributes(android.media.AudioAttributes.Builder().setUsage(android.media.AudioAttributes.USAGE_GAME)
                                .setContentType(android.media.AudioAttributes.CONTENT_TYPE_SONIFICATION).build())
                            .setAudioFormat(android.media.AudioFormat.Builder().setSampleRate(24000)
                                .setChannelMask(android.media.AudioFormat.CHANNEL_OUT_MONO)
                                .setEncoding(android.media.AudioFormat.ENCODING_PCM_16BIT).build())
                            .setTransferMode(android.media.AudioTrack.MODE_STATIC)
                            .setBufferSizeInBytes(count).build()
                        storyPlayer = track
                        if (track.write(data,46,count) == count) {
                            track.play()
                            android.util.Log.d("InvestCue", "playing=$id")
                        }
                        presentations.postDelayed({
                            if (storyPlayer === track) { track.release(); storyPlayer = null }
                        },1200L)
                    }
                }
            }
        }.also { it.startWatching() }
    }
    private fun stopStory() {
        generation++
        storyObserver?.stopWatching()
        storyObserver = null
        storyPlayer?.release()
        storyPlayer = null
    }
"""

APPLE = """
@MainActor
final class StoryFeedback {
    private var source: DispatchSourceFileSystemObject?
    private var player: AVAudioPlayer?
    private let folder = URL(fileURLWithPath: NSHomeDirectory())
        .appendingPathComponent("Library/Application Support/story-fx", isDirectory: true)

    func start() {
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let url = folder.appendingPathComponent("impact.bin")
        try? FileManager.default.removeItem(at: url)
        let fd = open(folder.path, O_EVTONLY)
        guard fd >= 0 else { return }
        let work = DispatchSource.makeFileSystemObjectSource(fileDescriptor: fd, eventMask: .write, queue: .main)
        work.setCancelHandler { close(fd) }
        work.setEventHandler { [weak self] in
            guard let self, let data = try? Data(contentsOf: url) else { return }
            try? FileManager.default.removeItem(at: url)
            guard UIApplication.shared.applicationState == .active, (2...64000).contains(data.count) else { return }
            if data[1] == 1 {
                switch data[0] {
                case 4, 6: UINotificationFeedbackGenerator().notificationOccurred(.success)
                case 5: UINotificationFeedbackGenerator().notificationOccurred(.warning)
                default: UIImpactFeedbackGenerator(style: .light).impactOccurred()
                }
            }
            guard data.count > 46 else { return }
            self.player = try? AVAudioPlayer(data: Data(data.dropFirst(2)))
            self.player?.play()
        }
        source = work
        work.resume()
    }
    func stop() {
        source?.cancel()
        source = nil
        player?.stop()
    }
}
"""


def install(sdk, replace):
    kt = sdk / "android/hybrid/app/src/main/java/exact/android/ExactActivity.kt"
    replace(kt, "    override fun onPause() {", ANDROID + "\n    override fun onPause() {\n        stopStory()")
    replace(kt, "        super.onResume()", "        super.onResume()\n        startStory()")
    swift = sdk / "apple/swift/App.swift"
    marker = "final class SceneDelegate: UIResponder, UIWindowSceneDelegate {"
    replace(swift, marker, "import AVFoundation\n" + APPLE + "\n" + marker + "\n  private let story = StoryFeedback()")
    marker = "  func sceneDidDisconnect(_ scene: UIScene) {"
    replace(swift, marker, marker + "\n    story.stop()")
    replace(swift, "    self.window = window", "    self.window = window\n    story.start()")
