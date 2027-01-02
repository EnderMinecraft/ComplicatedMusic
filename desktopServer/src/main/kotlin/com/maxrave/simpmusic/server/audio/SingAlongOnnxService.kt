/*
 * SimpMusic - https://github.com/maxrave-dev/SimpMusic
 * Copyright (C) 2023-present maxrave-dev and contributors
 *
 * Licensed under the GNU General Public License v3.0 with additional terms
 * under section 7 (see the LICENSE file). In short:
 * - Do not use this code in closed-source or non-GPL software. Any software
 *   that includes it and is distributed must be released, with its full
 *   source code, under the GPL v3.
 * - Keep this notice intact and show "Based on SimpMusic by maxrave-dev"
 *   in the app's About or Credits screen.
 * - Give modified versions a different name, application ID and icon, and do
 *   not use the SimpMusic name or logo.
 * - Do not use this code to train, fine-tune or evaluate AI models.
 *
 * Violations will be reported, including DMCA takedown notices to the
 * hosting service or app store.
 */

package com.maxrave.simpmusic.server.audio

import ai.onnxruntime.OnnxTensor
import ai.onnxruntime.OrtEnvironment
import ai.onnxruntime.OrtSession
import com.maxrave.domain.data.player.SingAlongControl
import com.maxrave.domain.data.player.SingAlongModel
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.serialization.Serializable
import java.io.BufferedInputStream
import java.io.DataInputStream
import java.io.DataOutputStream
import java.io.File
import java.io.FileInputStream
import java.io.FileOutputStream
import java.net.HttpURLConnection
import java.net.URI
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.FloatBuffer
import java.security.MessageDigest
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicReference
import java.util.zip.ZipInputStream
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.min
import kotlin.math.sin
import kotlin.math.sqrt

@Serializable
internal data class SingAlongStatusDto(
    val model: String,
    val installed: Boolean,
    val installedModels: List<String> = emptyList(),
    val downloading: Boolean,
    val progress: Int,
    val separating: Boolean,
    val separationProgress: Int,
    val ffmpegAvailable: Boolean,
    val ffmpegSource: String? = null,
    val ffmpegInstalling: Boolean = false,
    val ffmpegInstallProgress: Int = 0,
    val modelFile: String,
    val modelSizeMb: Int,
    val activeStemPath: String? = null,
    val activeProvider: String = "cpu",
    val error: String? = null,
)

private data class ModelSpec(
    val model: SingAlongModel,
    val fileName: String,
    val url: String,
    val sizeMb: Int,
)

/**
 * Desktop ONNX Runtime vocal-separation service supporting all three AI models:
 *
 * - **Open-Unmix UMX-HQ (`open-unmix`)**: ~36 MB MIT ONNX export (`MixDirective/open-unmix-umxhq-vocals-onnx`),
 *   magnitude STFT (`n_fft = 4096`, `hop = 1024`) vocal ratio mask -> fast CPU inference.
 * - **MDX-Net (`mdx-net`)**: ~64 MB (`UVR-MDX-NET-Inst_HQ_3.onnx`), chunk-streamed 7680-pt mixed-radix
 *   complex STFT -> direct instrumental stem.
 * - **HTDemucs 4-stem (`htdemucs`)**: ~166 MB MIT fp16-weights export (`StemSplitio/htdemucs-onnx`),
 *   raw stereo waveform `[1, 2, 343980]` -> sums `drums + bass + other` stems with 25% overlap-add.
 *
 * Handles Windows MSIX `LocalCache\Roaming` path virtualization, writes temp `ffmpeg` decodes to
 * `java.io.tmpdir`, caches output stems per `(track, model)`, and swaps into `mpv` via [onStemReady].
 */
internal object SingAlongOnnxService {
    private val MODEL_SPECS: Map<SingAlongModel, ModelSpec> =
        mapOf(
            SingAlongModel.OPEN_UNMIX to
                ModelSpec(
                    model = SingAlongModel.OPEN_UNMIX,
                    fileName = "open-unmix-umxhq-vocals.onnx",
                    url = "https://huggingface.co/MixDirective/open-unmix-umxhq-vocals-onnx/resolve/main/model.onnx",
                    sizeMb = 36,
                ),
            SingAlongModel.MDX_NET to
                ModelSpec(
                    model = SingAlongModel.MDX_NET,
                    fileName = "UVR-MDX-NET-Inst_HQ_3.onnx",
                    url = "https://github.com/TRvlvr/model_repo/releases/download/all_public_uvr_models/UVR-MDX-NET-Inst_HQ_3.onnx",
                    sizeMb = 64,
                ),
            SingAlongModel.HTDEMUCS to
                ModelSpec(
                    model = SingAlongModel.HTDEMUCS,
                    fileName = "htdemucs_fp16weights.onnx",
                    url = "https://huggingface.co/StemSplitio/htdemucs-onnx/resolve/main/htdemucs_fp16weights.onnx",
                    sizeMb = 166,
                ),
        )

    private const val FFMPEG_WIN_URL =
        "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip"

    private const val SAMPLE_RATE = 44_100
    private const val HOP_LENGTH = 1_024

    // MDX-Net (UVR-MDX-NET-Inst_HQ_3.onnx)
    private const val MDX_N_FFT = 7_680 // 512 * 15
    private const val MDX_N_BINS = MDX_N_FFT / 2 + 1 // 3841
    private const val MDX_DIM_F = 3_072
    private const val MDX_DIM_T = 256
    private const val MDX_COMPENSATION = 1.02f

    // Open-Unmix UMX-HQ vocals
    private const val UMX_N_FFT = 4_096
    private const val UMX_N_BINS = UMX_N_FFT / 2 + 1 // 2049
    private const val UMX_CHUNK_FRAMES = 256

    // HTDemucs 4-stem (raw stereo waveform)
    private const val DEMUCS_SEGMENT = 343_980
    private const val DEMUCS_OVERLAP = 85_995 // 25%
    private const val DEMUCS_STRIDE = DEMUCS_SEGMENT - DEMUCS_OVERLAP // 257985

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val downloading = AtomicBoolean(false)
    private val downloadProgress = AtomicInteger(0)
    private val separating = AtomicBoolean(false)
    private val separationProgress = AtomicInteger(0)
    private val ffmpegInstalling = AtomicBoolean(false)
    private val ffmpegInstallProgress = AtomicInteger(0)
    private val lastError = AtomicReference<String?>(null)
    private val activeStemPath = AtomicReference<String?>(null)

    @Volatile
    var onStemReady: ((String?) -> Unit)? = null

    @Volatile
    private var cachedSession: OrtSession? = null

    @Volatile
    private var cachedSessionPath: String? = null

    @Volatile
    private var activeProvider: String = "cpu"

    @Volatile
    private var cachedFfmpegPath: String? = null

    @Volatile
    private var cachedFfmpegSource: String? = null

    @Volatile
    private var ffmpegChecked: Boolean = false

    private fun appDataRoot(): File {
        val os = System.getProperty("os.name").orEmpty().lowercase()
        val base =
            when {
                os.contains("win") -> {
                    System.getenv("APPDATA")?.takeIf { it.isNotBlank() }?.let(::File)
                        ?: File(System.getProperty("user.home"), "AppData/Roaming")
                }

                os.contains("mac") -> File(System.getProperty("user.home"), "Library/Application Support")
                else -> {
                    System.getenv("XDG_DATA_HOME")?.takeIf { it.isNotBlank() }?.let(::File)
                        ?: File(System.getProperty("user.home"), ".local/share")
                }
            }
        return File(base, "ComplicatedMusic").apply { mkdirs() }
    }

    private fun msixCandidateRoots(): List<File> {
        val os = System.getProperty("os.name").orEmpty().lowercase()
        if (!os.contains("win")) return emptyList()
        val localAppData =
            System.getenv("LOCALAPPDATA")?.takeIf { it.isNotBlank() }?.let(::File)
                ?: File(System.getProperty("user.home"), "AppData/Local")
        val packages = File(localAppData, "Packages")
        val matched =
            packages.listFiles { f ->
                f.isDirectory && f.name.startsWith("ComplicatedMusic_", ignoreCase = true)
            }.orEmpty()
        return matched.map { File(it, "LocalCache/Roaming/ComplicatedMusic") }
    }

    private fun modelsDir(): File = File(appDataRoot(), "models").apply { mkdirs() }

    private fun stemsDir(): File = File(appDataRoot(), "stems").apply { mkdirs() }

    private fun tempWorkDir(): File =
        File(System.getProperty("java.io.tmpdir"), "ComplicatedMusic/stems").apply { mkdirs() }

    private fun binDir(): File = File(appDataRoot(), "bin").apply { mkdirs() }

    private fun managedFfmpegFile(): File {
        val isWin = System.getProperty("os.name").orEmpty().lowercase().contains("win")
        return File(binDir(), if (isWin) "ffmpeg.exe" else "ffmpeg")
    }

    private fun specFor(model: SingAlongModel): ModelSpec =
        MODEL_SPECS[model] ?: MODEL_SPECS.getValue(SingAlongModel.MDX_NET)

    fun modelFile(model: SingAlongModel = SingAlongControl.model): File {
        val spec = specFor(model)
        val primary = File(modelsDir(), spec.fileName)
        if (primary.isFile && primary.length() > 1_000_000L) return primary
        for (root in msixCandidateRoots()) {
            val candidate = File(File(root, "models"), spec.fileName)
            if (candidate.isFile && candidate.length() > 1_000_000L) return candidate
        }
        return primary
    }

    fun isModelInstalled(model: SingAlongModel = SingAlongControl.model): Boolean {
        if (model == SingAlongModel.LEGACY) return true
        val file = modelFile(model)
        return file.isFile && file.length() > 1_000_000L
    }

    private fun installedModelIds(): List<String> =
        MODEL_SPECS.keys.filter { isModelInstalled(it) }.map { it.id }

    private fun resolveFfmpegExecutable(): String? {
        if (ffmpegChecked) return cachedFfmpegPath
        val managedCandidates =
            listOf(managedFfmpegFile()) + msixCandidateRoots().map { File(File(it, "bin"), managedFfmpegFile().name) }
        val managed = managedCandidates.firstOrNull { it.isFile && it.length() > 100_000L }
        if (managed != null) {
            cachedFfmpegPath = managed.absolutePath
            cachedFfmpegSource = "managed"
            ffmpegChecked = true
            return cachedFfmpegPath
        }
        val onPath =
            try {
                val proc = ProcessBuilder("ffmpeg", "-version").redirectErrorStream(true).start()
                proc.waitFor() == 0
            } catch (_: Throwable) {
                false
            }
        cachedFfmpegPath = if (onPath) "ffmpeg" else null
        cachedFfmpegSource = if (onPath) "path" else null
        ffmpegChecked = true
        return cachedFfmpegPath
    }

    fun isFfmpegAvailable(): Boolean = resolveFfmpegExecutable() != null

    fun status(modelId: String? = null): SingAlongStatusDto {
        val effective =
            modelId?.let(SingAlongModel::fromId)?.takeIf { it != SingAlongModel.LEGACY }
                ?: SingAlongControl.model.takeIf { it != SingAlongModel.LEGACY }
                ?: SingAlongModel.MDX_NET
        val spec = specFor(effective)
        return SingAlongStatusDto(
            model = effective.id,
            installed = isModelInstalled(effective),
            installedModels = installedModelIds(),
            downloading = downloading.get(),
            progress = downloadProgress.get(),
            separating = separating.get(),
            separationProgress = separationProgress.get(),
            ffmpegAvailable = isFfmpegAvailable(),
            ffmpegSource = cachedFfmpegSource,
            ffmpegInstalling = ffmpegInstalling.get(),
            ffmpegInstallProgress = ffmpegInstallProgress.get(),
            modelFile = spec.fileName,
            modelSizeMb = spec.sizeMb,
            activeStemPath = activeStemPath.get(),
            activeProvider = activeProvider,
            error = lastError.get(),
        )
    }

    fun startFfmpegInstall(): SingAlongStatusDto {
        if (isFfmpegAvailable()) {
            lastError.set(null)
            ffmpegInstallProgress.set(100)
            return status()
        }
        val isWin = System.getProperty("os.name").orEmpty().lowercase().contains("win")
        if (!isWin) {
            lastError.set("Auto-install is Windows-only; install ffmpeg via your package manager (e.g. apt/brew install ffmpeg).")
            return status()
        }
        if (!ffmpegInstalling.compareAndSet(false, true)) {
            return status()
        }
        ffmpegInstallProgress.set(0)
        lastError.set(null)
        scope.launch {
            val tmpZip = File(tempWorkDir(), "ffmpeg-release-essentials.zip.part")
            val target = managedFfmpegFile()
            val tmpExe = File(target.parentFile, "${target.name}.part")
            try {
                target.parentFile?.mkdirs()
                val conn = (URI(FFMPEG_WIN_URL).toURL().openConnection() as HttpURLConnection).apply {
                    instanceFollowRedirects = true
                    connectTimeout = 20_000
                    readTimeout = 60_000
                    setRequestProperty("User-Agent", "ComplicatedMusic/Desktop")
                }
                try {
                    val code = conn.responseCode
                    check(code in 200..299) { "HTTP $code downloading ffmpeg" }
                    val total = conn.contentLengthLong
                    var received = 0L
                    conn.inputStream.use { input ->
                        FileOutputStream(tmpZip).use { out ->
                            val buf = ByteArray(64 * 1024)
                            while (true) {
                                val read = input.read(buf)
                                if (read <= 0) break
                                out.write(buf, 0, read)
                                received += read
                                if (total > 0) {
                                    ffmpegInstallProgress.set(((received * 85L) / total).toInt().coerceIn(0, 85))
                                }
                            }
                            out.flush()
                        }
                    }
                } finally {
                    conn.disconnect()
                }
                ffmpegInstallProgress.set(90)
                var extracted = false
                ZipInputStream(BufferedInputStream(FileInputStream(tmpZip))).use { zip ->
                    while (true) {
                        val entry = zip.nextEntry ?: break
                        val norm = entry.name.replace('\\', '/')
                        if (!entry.isDirectory && (norm.endsWith("/bin/ffmpeg.exe", ignoreCase = true) || norm.equals("ffmpeg.exe", ignoreCase = true))) {
                            FileOutputStream(tmpExe).use { out ->
                                val buf = ByteArray(64 * 1024)
                                while (true) {
                                    val read = zip.read(buf)
                                    if (read <= 0) break
                                    out.write(buf, 0, read)
                                }
                                out.flush()
                            }
                            extracted = true
                            zip.closeEntry()
                            break
                        }
                        zip.closeEntry()
                    }
                }
                check(extracted && tmpExe.isFile && tmpExe.length() > 100_000L) {
                    "Could not find bin/ffmpeg.exe in downloaded archive"
                }
                if (target.exists()) target.delete()
                check(tmpExe.renameTo(target)) { "Could not move ffmpeg.exe into ${target.parent}" }
                cachedFfmpegPath = target.absolutePath
                cachedFfmpegSource = "managed"
                ffmpegChecked = true
                ffmpegInstallProgress.set(100)
            } catch (t: Throwable) {
                tmpExe.delete()
                lastError.set(t.message ?: "ffmpeg auto-install failed")
            } finally {
                tmpZip.delete()
                ffmpegInstalling.set(false)
            }
        }
        return status()
    }

    fun startDownload(modelId: String? = null): SingAlongStatusDto {
        val requested =
            modelId?.let(SingAlongModel::fromId)?.takeIf { it != SingAlongModel.LEGACY }
                ?: SingAlongControl.model.takeIf { it != SingAlongModel.LEGACY }
                ?: SingAlongModel.MDX_NET
        val spec = specFor(requested)
        if (isModelInstalled(requested)) {
            lastError.set(null)
            downloadProgress.set(100)
            return status(requested.id)
        }
        if (!downloading.compareAndSet(false, true)) {
            return status(requested.id)
        }
        downloadProgress.set(0)
        lastError.set(null)
        scope.launch {
            val target = File(modelsDir(), spec.fileName)
            val part = File(target.parentFile, "${spec.fileName}.part")
            try {
                target.parentFile?.mkdirs()
                val conn = (URI(spec.url).toURL().openConnection() as HttpURLConnection).apply {
                    instanceFollowRedirects = true
                    connectTimeout = 20_000
                    readTimeout = 60_000
                    setRequestProperty("User-Agent", "ComplicatedMusic/Desktop")
                }
                try {
                    val code = conn.responseCode
                    check(code in 200..299) { "HTTP $code downloading ${spec.fileName}" }
                    val total = conn.contentLengthLong
                    var received = 0L
                    conn.inputStream.use { input ->
                        FileOutputStream(part).use { out ->
                            val buf = ByteArray(64 * 1024)
                            while (true) {
                                val read = input.read(buf)
                                if (read <= 0) break
                                out.write(buf, 0, read)
                                received += read
                                if (total > 0) {
                                    downloadProgress.set(((received * 100L) / total).toInt().coerceIn(0, 99))
                                }
                            }
                            out.flush()
                        }
                    }
                } finally {
                    conn.disconnect()
                }
                if (target.exists()) target.delete()
                check(part.renameTo(target)) { "Could not move ${spec.fileName} into place" }
                downloadProgress.set(100)
            } catch (t: Throwable) {
                part.delete()
                lastError.set(t.message ?: "Download failed")
            } finally {
                downloading.set(false)
            }
        }
        return status(requested.id)
    }

    fun startSeparation(source: String, trackId: String? = null, modelId: String? = null): SingAlongStatusDto {
        val activeModel =
            modelId?.let(SingAlongModel::fromId)?.takeIf { it != SingAlongModel.LEGACY }
                ?: SingAlongControl.model.takeIf { it != SingAlongModel.LEGACY }
                ?: SingAlongModel.MDX_NET
        val spec = specFor(activeModel)
        if (!isModelInstalled(activeModel)) {
            lastError.set("${activeModel.label} (${spec.fileName}) not downloaded yet. Using Legacy crossover.")
            return status(activeModel.id)
        }
        val keySource = trackId?.takeIf { it.isNotBlank() } ?: source
        val stemName = "${sha256Short(keySource)}_${activeModel.id}_inst.wav"
        val cachedStem = File(stemsDir(), stemName)
        if (cachedStem.isFile && cachedStem.length() > 44L) {
            val path = cachedStem.absolutePath
            activeStemPath.set(path)
            SingAlongControl.activeStemPath = path
            separationProgress.set(100)
            lastError.set(null)
            onStemReady?.invoke(path)
            return status(activeModel.id)
        }
        if (!separating.compareAndSet(false, true)) {
            return status(activeModel.id)
        }
        separationProgress.set(0)
        lastError.set(null)
        scope.launch {
            var tempInputWav: File? = null
            try {
                val inputWav =
                    if (source.endsWith(".wav", ignoreCase = true) && File(source).isFile) {
                        File(source)
                    } else {
                        check(isFfmpegAvailable()) {
                            "ffmpeg not found. Click Install ffmpeg in Settings → QoL or add ffmpeg to PATH."
                        }
                        val decoded = File(tempWorkDir(), "${sha256Short(keySource)}_in.wav")
                        tempInputWav = decoded
                        decodeToWav(source, decoded)
                        decoded
                    }
                val (left, right, sampleRate) = readStereoWav(inputWav)
                check(sampleRate == SAMPLE_RATE) {
                    "Expected $SAMPLE_RATE Hz WAV (got $sampleRate Hz). Ensure ffmpeg resamples input."
                }
                val (outL, outR) =
                    when (activeModel) {
                        SingAlongModel.OPEN_UNMIX -> runOpenUnmix(left, right)
                        SingAlongModel.HTDEMUCS -> runHtDemucs(left, right)
                        SingAlongModel.MDX_NET, SingAlongModel.LEGACY -> runMdxNet(left, right)
                    }
                cachedStem.parentFile?.mkdirs()
                val outPart = File(cachedStem.parentFile, "${cachedStem.name}.part")
                writeStereoWav(outPart, outL, outR, SAMPLE_RATE)
                if (cachedStem.exists()) cachedStem.delete()
                check(outPart.renameTo(cachedStem)) { "Failed to finalize instrumental stem" }
                val path = cachedStem.absolutePath
                activeStemPath.set(path)
                SingAlongControl.activeStemPath = path
                separationProgress.set(100)
                onStemReady?.invoke(path)
            } catch (t: Throwable) {
                lastError.set(t.message ?: "${activeModel.label} separation failed")
            } finally {
                tempInputWav?.delete()
                separating.set(false)
            }
        }
        return status(activeModel.id)
    }

    private fun decodeToWav(source: String, dest: File) {
        dest.parentFile?.mkdirs()
        val ffmpegBin =
            checkNotNull(resolveFfmpegExecutable()) {
                "ffmpeg is not installed. Click Install ffmpeg in Settings → QoL."
            }
        val cmd =
            listOf(
                ffmpegBin,
                "-y",
                "-loglevel",
                "error",
                "-i",
                source,
                "-ac",
                "2",
                "-ar",
                SAMPLE_RATE.toString(),
                "-sample_fmt",
                "s16",
                dest.absolutePath,
            )
        val proc = ProcessBuilder(cmd).redirectErrorStream(true).start()
        val output = proc.inputStream.bufferedReader().readText()
        val exit = proc.waitFor()
        check(exit == 0 && dest.isFile) {
            "ffmpeg failed (exit $exit): ${output.take(240)}"
        }
    }

    @Synchronized
    private fun getOrCreateSession(model: SingAlongModel): OrtSession {
        val modelPath = modelFile(model).absolutePath
        val existing = cachedSession
        if (existing != null && cachedSessionPath == modelPath) return existing
        existing?.close()
        val env = OrtEnvironment.getEnvironment()
        val opts =
            OrtSession.SessionOptions().apply {
                setOptimizationLevel(OrtSession.SessionOptions.OptLevel.ALL_OPT)
                setIntraOpNumThreads(Runtime.getRuntime().availableProcessors().coerceIn(2, 8))
            }
        var provider = "cpu"
        try {
            opts.addCUDA(0)
            provider = "cuda"
        } catch (_: Throwable) {
            try {
                opts.addDirectML(0)
                provider = "directml"
            } catch (_: Throwable) {
                provider = "cpu"
            }
        }
        val session =
            try {
                env.createSession(modelPath, opts)
            } catch (_: Throwable) {
                // Retry strictly on CPU if a GPU EP was registered but CUDA/DirectML DLLs are missing.
                provider = "cpu"
                val cpuOpts =
                    OrtSession.SessionOptions().apply {
                        setOptimizationLevel(OrtSession.SessionOptions.OptLevel.ALL_OPT)
                        setIntraOpNumThreads(Runtime.getRuntime().availableProcessors().coerceIn(2, 8))
                    }
                env.createSession(modelPath, cpuOpts)
            }
        activeProvider = provider
        cachedSession = session
        cachedSessionPath = modelPath
        return session
    }

    /**
     * Open-Unmix UMX-HQ vocals ONNX (`[1, 2, 2049, frames]` magnitude STFT -> ratio mask).
     * Fast, lightweight (~36 MB), pure radix-2 `4096`-pt FFT.
     */
    private fun runOpenUnmix(left: FloatArray, right: FloatArray): Pair<FloatArray, FloatArray> {
        val nSamples = min(left.size, right.size)
        val pad = UMX_N_FFT / 2
        val paddedLen = nSamples + 2 * pad
        val nFrames = ((paddedLen - UMX_N_FFT) / HOP_LENGTH) + 1

        val window = FloatArray(UMX_N_FFT) { i ->
            (0.5 * (1.0 - cos(2.0 * PI * i / UMX_N_FFT))).toFloat()
        }
        val chunkWin = FloatArray(UMX_CHUNK_FRAMES) { t ->
            (0.5 * (1.0 - cos(2.0 * PI * (t + 0.5) / UMX_CHUNK_FRAMES))).toFloat()
        }
        val fft = Radix2Fft(UMX_N_FFT)
        val env = OrtEnvironment.getEnvironment()
        val session = getOrCreateSession(SingAlongModel.OPEN_UNMIX)
        val inputName = session.inputNames.first()

        val workRe = FloatArray(UMX_N_FFT)
        val workIm = FloatArray(UMX_N_FFT)
        val specLR = Array(UMX_CHUNK_FRAMES) { FloatArray(UMX_N_BINS) }
        val specLI = Array(UMX_CHUNK_FRAMES) { FloatArray(UMX_N_BINS) }
        val specRR = Array(UMX_CHUNK_FRAMES) { FloatArray(UMX_N_BINS) }
        val specRI = Array(UMX_CHUNK_FRAMES) { FloatArray(UMX_N_BINS) }

        val outL = FloatArray(nSamples)
        val outR = FloatArray(nSamples)
        val winNorm = FloatArray(nSamples)

        val step = UMX_CHUNK_FRAMES / 2
        val nChunks = ((nFrames - 1) / step) + 1

        fun sampleAt(arr: FloatArray, paddedIdx: Int): Float {
            val orig = paddedIdx - pad
            return if (orig in 0 until nSamples) arr[orig] else 0f
        }

        for (chunkIdx in 0 until nChunks) {
            val startFrame = chunkIdx * step
            val validFrames = min(UMX_CHUNK_FRAMES, nFrames - startFrame)
            if (validFrames <= 0) break
            val shape = longArrayOf(1L, 2L, UMX_N_BINS.toLong(), validFrames.toLong())
            val cStride = UMX_N_BINS * validFrames
            val magBuf = FloatArray(2 * cStride)

            for (t in 0 until validFrames) {
                val offset = (startFrame + t) * HOP_LENGTH

                for (i in 0 until UMX_N_FFT) {
                    workRe[i] = sampleAt(left, offset + i) * window[i]
                    workIm[i] = 0f
                }
                fft.forward(workRe, workIm)
                System.arraycopy(workRe, 0, specLR[t], 0, UMX_N_BINS)
                System.arraycopy(workIm, 0, specLI[t], 0, UMX_N_BINS)
                for (b in 0 until UMX_N_BINS) {
                    val re = workRe[b]
                    val im = workIm[b]
                    magBuf[b * validFrames + t] = sqrt(re * re + im * im)
                }

                for (i in 0 until UMX_N_FFT) {
                    workRe[i] = sampleAt(right, offset + i) * window[i]
                    workIm[i] = 0f
                }
                fft.forward(workRe, workIm)
                System.arraycopy(workRe, 0, specRR[t], 0, UMX_N_BINS)
                System.arraycopy(workIm, 0, specRI[t], 0, UMX_N_BINS)
                for (b in 0 until UMX_N_BINS) {
                    val re = workRe[b]
                    val im = workIm[b]
                    magBuf[cStride + b * validFrames + t] = sqrt(re * re + im * im)
                }
            }

            OnnxTensor.createTensor(env, FloatBuffer.wrap(magBuf), shape).use { inTensor ->
                session.run(mapOf(inputName to inTensor)).use { results ->
                    val vocalMag = (results[0] as OnnxTensor).floatBuffer
                    for (t in 0 until validFrames) {
                        val offset = (startFrame + t) * HOP_LENGTH
                        val cw = chunkWin[t]

                        // Left channel: instrumental = mix * (1 - clamp(vocalMag / mixMag, 0, 1))
                        val sLR = specLR[t]
                        val sLI = specLI[t]
                        for (b in 0 until UMX_N_BINS) {
                            val idx = b * validFrames + t
                            val mixM = magBuf[idx]
                            val keep = if (mixM > 1e-7f) (1f - (vocalMag.get(idx) / mixM)).coerceIn(0f, 1f) else 0f
                            val r = sLR[b] * keep
                            val im = sLI[b] * keep
                            workRe[b] = r
                            workIm[b] = im
                            if (b in 1 until UMX_N_BINS - 1) {
                                workRe[UMX_N_FFT - b] = r
                                workIm[UMX_N_FFT - b] = -im
                            }
                        }
                        workIm[0] = 0f
                        workIm[UMX_N_BINS - 1] = 0f
                        fft.inverse(workRe, workIm)
                        for (i in 0 until UMX_N_FFT) {
                            val orig = offset + i - pad
                            if (orig in 0 until nSamples) {
                                val w = window[i] * cw
                                outL[orig] += workRe[i] * w
                                winNorm[orig] += window[i] * w
                            }
                        }

                        // Right channel
                        val sRR = specRR[t]
                        val sRI = specRI[t]
                        for (b in 0 until UMX_N_BINS) {
                            val idx = cStride + b * validFrames + t
                            val mixM = magBuf[idx]
                            val keep = if (mixM > 1e-7f) (1f - (vocalMag.get(idx) / mixM)).coerceIn(0f, 1f) else 0f
                            val r = sRR[b] * keep
                            val im = sRI[b] * keep
                            workRe[b] = r
                            workIm[b] = im
                            if (b in 1 until UMX_N_BINS - 1) {
                                workRe[UMX_N_FFT - b] = r
                                workIm[UMX_N_FFT - b] = -im
                            }
                        }
                        workIm[0] = 0f
                        workIm[UMX_N_BINS - 1] = 0f
                        fft.inverse(workRe, workIm)
                        for (i in 0 until UMX_N_FFT) {
                            val orig = offset + i - pad
                            if (orig in 0 until nSamples) {
                                outR[orig] += workRe[i] * window[i] * cw
                            }
                        }
                    }
                }
            }
            separationProgress.set((((chunkIdx + 1) * 95) / nChunks).coerceIn(1, 95))
        }

        for (i in 0 until nSamples) {
            val norm = winNorm[i]
            val inv = if (norm > 1e-6f) 1f / norm else 1f
            outL[i] = (outL[i] * inv).coerceIn(-1f, 1f)
            outR[i] = (outR[i] * inv).coerceIn(-1f, 1f)
        }
        return outL to outR
    }

    /**
     * HTDemucs 4-stem ONNX (`StemSplitio/htdemucs-onnx`):
     * raw stereo input `[1, 2, 343980]` -> output `[1, 4, 2, 343980]` (`drums, bass, other, vocals`).
     * Sums `drums + bass + other` with 25% linear overlap-add to build the instrumental stem.
     */
    private fun runHtDemucs(left: FloatArray, right: FloatArray): Pair<FloatArray, FloatArray> {
        val nSamples = min(left.size, right.size)
        val env = OrtEnvironment.getEnvironment()
        val session = getOrCreateSession(SingAlongModel.HTDEMUCS)
        val inputName = session.inputNames.first()
        val shape = longArrayOf(1L, 2L, DEMUCS_SEGMENT.toLong())
        val inBuf = FloatArray(2 * DEMUCS_SEGMENT)

        // Trapezoidal crossfade window (linear ramp over overlap edges)
        val win = FloatArray(DEMUCS_SEGMENT) { i ->
            when {
                i < DEMUCS_OVERLAP -> (i + 1).toFloat() / DEMUCS_OVERLAP
                i >= DEMUCS_SEGMENT - DEMUCS_OVERLAP -> (DEMUCS_SEGMENT - i).toFloat() / DEMUCS_OVERLAP
                else -> 1f
            }
        }

        val outL = FloatArray(nSamples)
        val outR = FloatArray(nSamples)
        val weight = FloatArray(nSamples)

        val nChunks = if (nSamples <= DEMUCS_SEGMENT) 1 else ((nSamples - DEMUCS_OVERLAP - 1) / DEMUCS_STRIDE) + 1
        val stemStride = 2 * DEMUCS_SEGMENT // per-stem [2, 343980]

        for (chunkIdx in 0 until nChunks) {
            val start = chunkIdx * DEMUCS_STRIDE
            val copyLen = min(DEMUCS_SEGMENT, nSamples - start).coerceAtLeast(0)
            inBuf.fill(0f)
            if (copyLen > 0) {
                System.arraycopy(left, start, inBuf, 0, copyLen)
                System.arraycopy(right, start, inBuf, DEMUCS_SEGMENT, copyLen)
            }

            OnnxTensor.createTensor(env, FloatBuffer.wrap(inBuf), shape).use { inTensor ->
                session.run(mapOf(inputName to inTensor)).use { results ->
                    val stems = (results[0] as OnnxTensor).floatBuffer
                    // Sum stems 0 (drums) + 1 (bass) + 2 (other); skip 3 (vocals).
                    for (i in 0 until copyLen) {
                        val w = win[i]
                        val instL =
                            stems.get(i) +
                                stems.get(stemStride + i) +
                                stems.get(2 * stemStride + i)
                        val instR =
                            stems.get(DEMUCS_SEGMENT + i) +
                                stems.get(stemStride + DEMUCS_SEGMENT + i) +
                                stems.get(2 * stemStride + DEMUCS_SEGMENT + i)
                        val dst = start + i
                        outL[dst] += instL * w
                        outR[dst] += instR * w
                        weight[dst] += w
                    }
                }
            }
            separationProgress.set((((chunkIdx + 1) * 95) / nChunks).coerceIn(1, 95))
        }

        for (i in 0 until nSamples) {
            val inv = if (weight[i] > 1e-6f) 1f / weight[i] else 1f
            outL[i] = (outL[i] * inv).coerceIn(-1f, 1f)
            outR[i] = (outR[i] * inv).coerceIn(-1f, 1f)
        }
        return outL to outR
    }

    /**
     * Chunk-streaming MDX-Net STFT -> ONNX Runtime -> overlap-add iSTFT pipeline.
     * Keeps only one `DIM_T = 256` frame chunk in memory (~20 MB working set).
     */
    private fun runMdxNet(left: FloatArray, right: FloatArray): Pair<FloatArray, FloatArray> {
        val nSamples = min(left.size, right.size)
        val pad = MDX_N_FFT / 2
        val paddedLen = nSamples + 2 * pad
        val nFrames = ((paddedLen - MDX_N_FFT) / HOP_LENGTH) + 1

        val window = FloatArray(MDX_N_FFT) { i ->
            (0.5 * (1.0 - cos(2.0 * PI * i / MDX_N_FFT))).toFloat()
        }
        val chunkWin = FloatArray(MDX_DIM_T) { t ->
            (0.5 * (1.0 - cos(2.0 * PI * (t + 0.5) / MDX_DIM_T))).toFloat()
        }
        val fft = MixedRadix7680Fft()

        val env = OrtEnvironment.getEnvironment()
        val session = getOrCreateSession(SingAlongModel.MDX_NET)
        val inputName = session.inputNames.first()
        val chunkShape = longArrayOf(1L, 4L, MDX_DIM_F.toLong(), MDX_DIM_T.toLong())
        val cStride = MDX_DIM_F * MDX_DIM_T

        val inputBuf = FloatArray(4 * cStride)
        val tailLR = Array(MDX_DIM_T) { FloatArray(MDX_N_BINS - MDX_DIM_F) }
        val tailLI = Array(MDX_DIM_T) { FloatArray(MDX_N_BINS - MDX_DIM_F) }
        val tailRR = Array(MDX_DIM_T) { FloatArray(MDX_N_BINS - MDX_DIM_F) }
        val tailRI = Array(MDX_DIM_T) { FloatArray(MDX_N_BINS - MDX_DIM_F) }
        val workRe = FloatArray(MDX_N_FFT)
        val workIm = FloatArray(MDX_N_FFT)
        val frameOutRe = FloatArray(MDX_DIM_F)
        val frameOutIm = FloatArray(MDX_DIM_F)

        val outL = FloatArray(nSamples)
        val outR = FloatArray(nSamples)
        val winNorm = FloatArray(nSamples)

        val chunkStep = MDX_DIM_T / 2
        val nChunks = ((nFrames - 1) / chunkStep) + 1

        fun sampleAt(arr: FloatArray, paddedIdx: Int): Float {
            val orig = paddedIdx - pad
            return if (orig in 0 until nSamples) arr[orig] else 0f
        }

        for (chunkIdx in 0 until nChunks) {
            val startFrame = chunkIdx * chunkStep
            inputBuf.fill(0f)

            for (t in 0 until MDX_DIM_T) {
                val frame = startFrame + t
                if (frame >= nFrames) break
                val offset = frame * HOP_LENGTH

                for (i in 0 until MDX_N_FFT) {
                    workRe[i] = sampleAt(left, offset + i) * window[i]
                    workIm[i] = 0f
                }
                fft.forward(workRe, workIm)
                for (b in 0 until MDX_DIM_F) {
                    val idx = b * MDX_DIM_T + t
                    inputBuf[idx] = workRe[b]
                    inputBuf[cStride + idx] = workIm[b]
                }
                val tLR = tailLR[t]
                val tLI = tailLI[t]
                for (b in MDX_DIM_F until MDX_N_BINS) {
                    val k = b - MDX_DIM_F
                    tLR[k] = workRe[b]
                    tLI[k] = workIm[b]
                }

                for (i in 0 until MDX_N_FFT) {
                    workRe[i] = sampleAt(right, offset + i) * window[i]
                    workIm[i] = 0f
                }
                fft.forward(workRe, workIm)
                for (b in 0 until MDX_DIM_F) {
                    val idx = b * MDX_DIM_T + t
                    inputBuf[2 * cStride + idx] = workRe[b]
                    inputBuf[3 * cStride + idx] = workIm[b]
                }
                val tRR = tailRR[t]
                val tRI = tailRI[t]
                for (b in MDX_DIM_F until MDX_N_BINS) {
                    val k = b - MDX_DIM_F
                    tRR[k] = workRe[b]
                    tRI[k] = workIm[b]
                }
            }

            OnnxTensor.createTensor(env, FloatBuffer.wrap(inputBuf), chunkShape).use { inTensor ->
                session.run(mapOf(inputName to inTensor)).use { results ->
                    val outFloats = (results[0] as OnnxTensor).floatBuffer
                    for (t in 0 until MDX_DIM_T) {
                        val frame = startFrame + t
                        if (frame >= nFrames) break
                        val cw = chunkWin[t]
                        val offset = frame * HOP_LENGTH

                        for (b in 0 until MDX_DIM_F) {
                            val idx = b * MDX_DIM_T + t
                            frameOutRe[b] = outFloats.get(idx)
                            frameOutIm[b] = outFloats.get(cStride + idx)
                        }
                        fillHermitianChunk(frameOutRe, frameOutIm, tailLR[t], tailLI[t], MDX_COMPENSATION, workRe, workIm)
                        fft.inverse(workRe, workIm)
                        for (i in 0 until MDX_N_FFT) {
                            val orig = offset + i - pad
                            if (orig in 0 until nSamples) {
                                val w = window[i] * cw
                                outL[orig] += workRe[i] * w
                                winNorm[orig] += window[i] * w
                            }
                        }

                        for (b in 0 until MDX_DIM_F) {
                            val idx = b * MDX_DIM_T + t
                            frameOutRe[b] = outFloats.get(2 * cStride + idx)
                            frameOutIm[b] = outFloats.get(3 * cStride + idx)
                        }
                        fillHermitianChunk(frameOutRe, frameOutIm, tailRR[t], tailRI[t], MDX_COMPENSATION, workRe, workIm)
                        fft.inverse(workRe, workIm)
                        for (i in 0 until MDX_N_FFT) {
                            val orig = offset + i - pad
                            if (orig in 0 until nSamples) {
                                outR[orig] += workRe[i] * window[i] * cw
                            }
                        }
                    }
                }
            }
            separationProgress.set((((chunkIdx + 1) * 95) / nChunks).coerceIn(1, 95))
        }

        for (i in 0 until nSamples) {
            val norm = winNorm[i]
            val inv = if (norm > 1e-6f) 1f / norm else 1f
            outL[i] = (outL[i] * inv).coerceIn(-1f, 1f)
            outR[i] = (outR[i] * inv).coerceIn(-1f, 1f)
        }
        return outL to outR
    }

    private fun fillHermitianChunk(
        outRe: FloatArray,
        outIm: FloatArray,
        tailRe: FloatArray,
        tailIm: FloatArray,
        scale: Float,
        re: FloatArray,
        im: FloatArray,
    ) {
        re[0] = outRe[0] * scale
        im[0] = 0f
        for (b in 1 until MDX_DIM_F) {
            val r = outRe[b] * scale
            val imVal = outIm[b] * scale
            re[b] = r
            im[b] = imVal
            re[MDX_N_FFT - b] = r
            im[MDX_N_FFT - b] = -imVal
        }
        for (b in MDX_DIM_F until MDX_N_BINS - 1) {
            val k = b - MDX_DIM_F
            val r = tailRe[k]
            val imVal = tailIm[k]
            re[b] = r
            im[b] = imVal
            re[MDX_N_FFT - b] = r
            im[MDX_N_FFT - b] = -imVal
        }
        val last = MDX_N_BINS - 1 - MDX_DIM_F
        re[MDX_N_BINS - 1] = tailRe[last]
        im[MDX_N_BINS - 1] = 0f
    }

    private fun readStereoWav(file: File): Triple<FloatArray, FloatArray, Int> {
        DataInputStream(BufferedInputStream(FileInputStream(file))).use { input ->
            val header = ByteArray(12)
            input.readFully(header)
            val riff = String(header, 0, 4, Charsets.US_ASCII)
            val wave = String(header, 8, 4, Charsets.US_ASCII)
            check(riff == "RIFF" && wave == "WAVE") { "Not a RIFF/WAVE file" }

            var channels = 0
            var sampleRate = 0
            var bitsPerSample = 0
            var dataBytes: ByteArray? = null

            while (true) {
                val idBuf = ByteArray(4)
                if (input.read(idBuf) < 4) break
                val id = String(idBuf, Charsets.US_ASCII)
                val size = Integer.reverseBytes(input.readInt())
                when (id) {
                    "fmt " -> {
                        val fmt = ByteArray(size)
                        input.readFully(fmt)
                        val bb = ByteBuffer.wrap(fmt).order(ByteOrder.LITTLE_ENDIAN)
                        val audioFormat = bb.short.toInt() and 0xFFFF
                        check(audioFormat == 1) { "Only PCM WAV is supported (got format $audioFormat)" }
                        channels = bb.short.toInt() and 0xFFFF
                        sampleRate = bb.int
                        bb.int
                        bb.short
                        bitsPerSample = bb.short.toInt() and 0xFFFF
                    }

                    "data" -> {
                        val bytes = ByteArray(size)
                        input.readFully(bytes)
                        dataBytes = bytes
                        break
                    }

                    else -> {
                        var remaining = size + (size and 1)
                        while (remaining > 0) {
                            val skipped = input.skipBytes(remaining)
                            if (skipped <= 0) break
                            remaining -= skipped
                        }
                    }
                }
            }

            check(bitsPerSample == 16 && channels >= 1 && dataBytes != null) {
                "Unsupported WAV format ($channels ch, $bitsPerSample-bit)"
            }
            val bb = ByteBuffer.wrap(dataBytes).order(ByteOrder.LITTLE_ENDIAN)
            val frameSize = channels * 2
            val nFrames = dataBytes.size / frameSize
            val left = FloatArray(nFrames)
            val right = FloatArray(nFrames)
            for (i in 0 until nFrames) {
                val l = bb.short / 32768f
                val r = if (channels >= 2) bb.short / 32768f else l
                left[i] = l
                right[i] = r
                for (c in 2 until channels) bb.short
            }
            return Triple(left, right, sampleRate)
        }
    }

    private fun writeStereoWav(file: File, left: FloatArray, right: FloatArray, sampleRate: Int) {
        val nSamples = min(left.size, right.size)
        val dataSize = nSamples * 4
        DataOutputStream(FileOutputStream(file)).use { out ->
            out.writeBytes("RIFF")
            out.writeInt(Integer.reverseBytes(36 + dataSize))
            out.writeBytes("WAVEfmt ")
            out.writeInt(Integer.reverseBytes(16))
            out.writeShort(java.lang.Short.reverseBytes(1).toInt())
            out.writeShort(java.lang.Short.reverseBytes(2).toInt())
            out.writeInt(Integer.reverseBytes(sampleRate))
            out.writeInt(Integer.reverseBytes(sampleRate * 4))
            out.writeShort(java.lang.Short.reverseBytes(4).toInt())
            out.writeShort(java.lang.Short.reverseBytes(16).toInt())
            out.writeBytes("data")
            out.writeInt(Integer.reverseBytes(dataSize))
            val bb = ByteBuffer.allocate(dataSize).order(ByteOrder.LITTLE_ENDIAN)
            for (i in 0 until nSamples) {
                bb.putShort((left[i].coerceIn(-1f, 1f) * 32767f).toInt().toShort())
                bb.putShort((right[i].coerceIn(-1f, 1f) * 32767f).toInt().toShort())
            }
            out.write(bb.array())
        }
    }

    private fun sha256Short(text: String): String {
        val digest = MessageDigest.getInstance("SHA-256").digest(text.toByteArray(Charsets.UTF_8))
        return digest.take(8).joinToString("") { "%02x".format(it) }
    }

    /** Power-of-two iterative Cooley-Tukey FFT used by Open-Unmix (`N = 4096`). */
    private class Radix2Fft(private val n: Int) {
        fun forward(re: FloatArray, im: FloatArray) = transform(re, im, inverse = false)

        fun inverse(re: FloatArray, im: FloatArray) {
            transform(re, im, inverse = true)
            val invN = 1f / n
            for (i in 0 until n) {
                re[i] *= invN
                im[i] *= invN
            }
        }

        private fun transform(re: FloatArray, im: FloatArray, inverse: Boolean) {
            var j = 0
            for (i in 1 until n) {
                var bit = n shr 1
                while (j and bit != 0) {
                    j = j xor bit
                    bit = bit shr 1
                }
                j = j xor bit
                if (i < j) {
                    val tr = re[i]
                    re[i] = re[j]
                    re[j] = tr
                    val ti = im[i]
                    im[i] = im[j]
                    im[j] = ti
                }
            }
            val sign = if (inverse) 2.0 * PI else -2.0 * PI
            var len = 2
            while (len <= n) {
                val half = len shr 1
                val ang = sign / len
                val wLenR = cos(ang).toFloat()
                val wLenI = sin(ang).toFloat()
                var i = 0
                while (i < n) {
                    var wr = 1f
                    var wi = 0f
                    for (k in 0 until half) {
                        val uR = re[i + k]
                        val uI = im[i + k]
                        val vIdx = i + k + half
                        val vR = re[vIdx] * wr - im[vIdx] * wi
                        val vI = re[vIdx] * wi + im[vIdx] * wr
                        re[i + k] = uR + vR
                        im[i + k] = uI + vI
                        re[vIdx] = uR - vR
                        im[vIdx] = uI - vI
                        val nextWr = wr * wLenR - wi * wLenI
                        wi = wr * wLenI + wi * wLenR
                        wr = nextWr
                    }
                    i += len
                }
                len = len shl 1
            }
        }
    }

    /** Exact mixed-radix FFT for MDX-Net (`N = 7680 = 512 * 15`). */
    private class MixedRadix7680Fft {
        private val n1 = 512
        private val n2 = 15
        private val n = MDX_N_FFT
        private val fft512 = Radix2Fft(n1)

        private val subRe = FloatArray(n1)
        private val subIm = FloatArray(n1)
        private val tmpRe = FloatArray(n)
        private val tmpIm = FloatArray(n)

        private val dft15CosFwd = Array(n2) { k -> FloatArray(n2) { m -> cos(-2.0 * PI * k * m / n2).toFloat() } }
        private val dft15SinFwd = Array(n2) { k -> FloatArray(n2) { m -> sin(-2.0 * PI * k * m / n2).toFloat() } }
        private val dft15CosInv = Array(n2) { k -> FloatArray(n2) { m -> cos(2.0 * PI * k * m / n2).toFloat() } }
        private val dft15SinInv = Array(n2) { k -> FloatArray(n2) { m -> sin(2.0 * PI * k * m / n2).toFloat() } }

        private val twCosFwd = Array(n2) { m -> FloatArray(n1) { k -> cos(-2.0 * PI * m * k / n).toFloat() } }
        private val twSinFwd = Array(n2) { m -> FloatArray(n1) { k -> sin(-2.0 * PI * m * k / n).toFloat() } }
        private val twCosInv = Array(n2) { m -> FloatArray(n1) { k -> cos(2.0 * PI * m * k / n).toFloat() } }
        private val twSinInv = Array(n2) { m -> FloatArray(n1) { k -> sin(2.0 * PI * m * k / n).toFloat() } }

        fun forward(re: FloatArray, im: FloatArray) = transform(re, im, inverse = false)

        fun inverse(re: FloatArray, im: FloatArray) {
            transform(re, im, inverse = true)
            val invN = 1f / n
            for (i in 0 until n) {
                re[i] *= invN
                im[i] *= invN
            }
        }

        private fun transform(re: FloatArray, im: FloatArray, inverse: Boolean) {
            for (m in 0 until n2) {
                for (j in 0 until n1) {
                    val src = j * n2 + m
                    subRe[j] = re[src]
                    subIm[j] = im[src]
                }
                if (inverse) {
                    // Unnormalized inverse for radix-2 stage (final 1/N applied once in inverse()).
                    for (j in 0 until n1) subIm[j] = -subIm[j]
                    fft512.forward(subRe, subIm)
                    for (j in 0 until n1) subIm[j] = -subIm[j]
                } else {
                    fft512.forward(subRe, subIm)
                }
                val base = m * n1
                for (k in 0 until n1) {
                    tmpRe[base + k] = subRe[k]
                    tmpIm[base + k] = subIm[k]
                }
            }

            val twCos = if (inverse) twCosInv else twCosFwd
            val twSin = if (inverse) twSinInv else twSinFwd
            val dCos = if (inverse) dft15CosInv else dft15CosFwd
            val dSin = if (inverse) dft15SinInv else dft15SinFwd

            val wr = FloatArray(n2)
            val wi = FloatArray(n2)
            for (k in 0 until n1) {
                for (m in 0 until n2) {
                    val base = m * n1 + k
                    val tr = tmpRe[base]
                    val ti = tmpIm[base]
                    val c = twCos[m][k]
                    val s = twSin[m][k]
                    wr[m] = tr * c - ti * s
                    wi[m] = tr * s + ti * c
                }
                for (q in 0 until n2) {
                    var sumR = 0f
                    var sumI = 0f
                    val cr = dCos[q]
                    val si = dSin[q]
                    for (m in 0 until n2) {
                        val c = cr[m]
                        val s = si[m]
                        sumR += wr[m] * c - wi[m] * s
                        sumI += wr[m] * s + wi[m] * c
                    }
                    val dst = q * n1 + k
                    re[dst] = sumR
                    im[dst] = sumI
                }
            }
        }
    }
}
