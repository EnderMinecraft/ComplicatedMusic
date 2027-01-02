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
    val error: String? = null,
)

/**
 * Desktop ONNX Runtime vocal-separation service backed by UVR MDX-Net (`UVR-MDX-NET-Inst_HQ_3.onnx`).
 *
 * - Downloads model weights on demand into the user data directory (atomic `.part` -> `.onnx` rename).
 * - Decodes non-WAV inputs via `ffmpeg` on `PATH` when available.
 * - Executes chunked STFT (`n_fft = 7680`, `hop_length = 1024`, `dim_f = 3072`, `dim_t = 256`) ->
 *   ONNX Runtime inference -> overlap-add iSTFT to produce a cached instrumental WAV stem.
 * - When the model is not installed, `ffmpeg` is unavailable, or inference fails, the caller keeps
 *   using the live 3-band Legacy mid-side crossover in mpv.
 */
internal object SingAlongOnnxService {
    private const val MODEL_FILENAME = "UVR-MDX-NET-Inst_HQ_3.onnx"
    private const val MODEL_URL =
        "https://github.com/TRvlvr/model_repo/releases/download/all_public_uvr_models/UVR-MDX-NET-Inst_HQ_3.onnx"
    private const val APPROX_MODEL_SIZE_MB = 64
    private const val FFMPEG_WIN_URL =
        "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip"

    // Exact parameters for UVR-MDX-NET-Inst_HQ_3.onnx
    private const val SAMPLE_RATE = 44_100
    private const val N_FFT = 7_680 // 512 * 15 (exact mixed-radix FFT below)
    private const val N_BINS = N_FFT / 2 + 1 // 3841
    private const val HOP_LENGTH = 1_024
    private const val DIM_F = 3_072
    private const val DIM_T = 256
    private const val COMPENSATION = 1.02f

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

    private fun modelsDir(): File = File(appDataRoot(), "models").apply { mkdirs() }

    private fun stemsDir(): File = File(appDataRoot(), "stems").apply { mkdirs() }

    private fun binDir(): File = File(appDataRoot(), "bin").apply { mkdirs() }

    private fun managedFfmpegFile(): File {
        val isWin = System.getProperty("os.name").orEmpty().lowercase().contains("win")
        return File(binDir(), if (isWin) "ffmpeg.exe" else "ffmpeg")
    }

    private fun msixCandidateRoots(): List<File> {
        val os = System.getProperty("os.name").orEmpty().lowercase()
        if (!os.contains("win")) return emptyList()
        val localAppData = System.getenv("LOCALAPPDATA")?.takeIf { it.isNotBlank() }?.let(::File)
            ?: File(System.getProperty("user.home"), "AppData/Local")
        val packages = File(localAppData, "Packages")
        val matched = packages.listFiles { f ->
            f.isDirectory && f.name.startsWith("ComplicatedMusic_", ignoreCase = true)
        }.orEmpty()
        return matched.map { File(it, "LocalCache/Roaming/ComplicatedMusic") }
    }

    private fun tempWorkDir(): File =
        File(System.getProperty("java.io.tmpdir"), "ComplicatedMusic/stems").apply { mkdirs() }

    fun modelFile(): File {
        val primary = File(modelsDir(), MODEL_FILENAME)
        if (primary.isFile && primary.length() > 1_000_000L) return primary
        for (root in msixCandidateRoots()) {
            val candidate = File(File(root, "models"), MODEL_FILENAME)
            if (candidate.isFile && candidate.length() > 1_000_000L) return candidate
        }
        return primary
    }

    fun isModelInstalled(): Boolean {
        val file = modelFile()
        return file.isFile && file.length() > 1_000_000L
    }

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
            val tmpZip = File(binDir(), "ffmpeg-release-essentials.zip.part")
            val target = managedFfmpegFile()
            val tmpExe = File(target.parentFile, "${target.name}.part")
            try {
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
                                    // Reserve 0..85% for download and 85..99% for extraction.
                                    val pct = ((received * 85L) / total).toInt().coerceIn(0, 85)
                                    ffmpegInstallProgress.set(pct)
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

    fun status(): SingAlongStatusDto =
        SingAlongStatusDto(
            model = SingAlongControl.model.id,
            installed = isModelInstalled(),
            downloading = downloading.get(),
            progress = downloadProgress.get(),
            separating = separating.get(),
            separationProgress = separationProgress.get(),
            ffmpegAvailable = isFfmpegAvailable(),
            ffmpegSource = cachedFfmpegSource,
            ffmpegInstalling = ffmpegInstalling.get(),
            ffmpegInstallProgress = ffmpegInstallProgress.get(),
            modelFile = modelFile().name,
            modelSizeMb = APPROX_MODEL_SIZE_MB,
            activeStemPath = activeStemPath.get(),
            error = lastError.get(),
        )

    fun startDownload(modelId: String? = null): SingAlongStatusDto {
        val requested = modelId?.let(SingAlongModel::fromId) ?: SingAlongControl.model
        if (requested != SingAlongModel.MDX_NET && requested != SingAlongModel.LEGACY) {
            lastError.set("${requested.label} ONNX pack is not wired yet; download MDX-Net for desktop AI separation.")
            return status()
        }
        if (isModelInstalled()) {
            lastError.set(null)
            downloadProgress.set(100)
            return status()
        }
        if (!downloading.compareAndSet(false, true)) {
            return status()
        }
        downloadProgress.set(0)
        lastError.set(null)
        scope.launch {
            val target = modelFile()
            val part = File(target.parentFile, "$MODEL_FILENAME.part")
            try {
                val conn = (URI(MODEL_URL).toURL().openConnection() as HttpURLConnection).apply {
                    instanceFollowRedirects = true
                    connectTimeout = 20_000
                    readTimeout = 60_000
                    setRequestProperty("User-Agent", "ComplicatedMusic/Desktop")
                }
                try {
                    val code = conn.responseCode
                    check(code in 200..299) { "HTTP $code downloading $MODEL_FILENAME" }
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
                                    val pct = ((received * 100L) / total).toInt().coerceIn(0, 99)
                                    downloadProgress.set(pct)
                                }
                            }
                            out.flush()
                        }
                    }
                } finally {
                    conn.disconnect()
                }
                if (target.exists()) target.delete()
                check(part.renameTo(target)) { "Could not move downloaded model into place" }
                downloadProgress.set(100)
            } catch (t: Throwable) {
                part.delete()
                lastError.set(t.message ?: "Download failed")
            } finally {
                downloading.set(false)
            }
        }
        return status()
    }

    fun startSeparation(source: String, trackId: String? = null): SingAlongStatusDto {
        if (!isModelInstalled()) {
            lastError.set("MDX-Net model not downloaded yet. Using Legacy crossover.")
            return status()
        }
        val keySource = trackId?.takeIf { it.isNotBlank() } ?: source
        val cachedStem = File(stemsDir(), "${sha256Short(keySource)}_inst.wav")
        if (cachedStem.isFile && cachedStem.length() > 44L) {
            val path = cachedStem.absolutePath
            activeStemPath.set(path)
            SingAlongControl.activeStemPath = path
            separationProgress.set(100)
            lastError.set(null)
            onStemReady?.invoke(path)
            return status()
        }
        if (!separating.compareAndSet(false, true)) {
            return status()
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
                            "ffmpeg not found on PATH; install ffmpeg to decode non-WAV audio for MDX-Net."
                        }
                        val decoded = File(tempWorkDir(), "${sha256Short(keySource)}_in.wav")
                        tempInputWav = decoded
                        decodeToWav(source, decoded)
                        decoded
                    }
                val (left, right, sampleRate) = readStereoWav(inputWav)
                check(sampleRate == SAMPLE_RATE) {
                    "Expected ${SAMPLE_RATE} Hz WAV (got $sampleRate Hz). Ensure ffmpeg resamples input."
                }
                val (outL, outR) = runMdxNet(left, right)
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
                lastError.set(t.message ?: "MDX-Net separation failed")
            } finally {
                tempInputWav?.delete()
                separating.set(false)
            }
        }
        return status()
    }

    private fun decodeToWav(source: String, dest: File) {
        dest.parentFile?.mkdirs()
        val ffmpegBin = checkNotNull(resolveFfmpegExecutable()) {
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
    private fun getOrCreateSession(): OrtSession {
        val model = modelFile()
        val path = model.absolutePath
        val existing = cachedSession
        if (existing != null && cachedSessionPath == path) return existing
        existing?.close()
        val env = OrtEnvironment.getEnvironment()
        val opts = OrtSession.SessionOptions().apply {
            setOptimizationLevel(OrtSession.SessionOptions.OptLevel.ALL_OPT)
            setIntraOpNumThreads(Runtime.getRuntime().availableProcessors().coerceIn(2, 8))
        }
        val session = env.createSession(path, opts)
        cachedSession = session
        cachedSessionPath = path
        return session
    }

    /**
     * Chunk-streaming MDX-Net STFT -> ONNX Runtime -> overlap-add iSTFT pipeline.
     *
     * Keeps only one `DIM_T = 256` frame chunk of STFT data in memory at a time (~30 MB working set)
     * instead of allocating full-song spectrograms (~1.3+ GB for a 4-minute track).
     */
    private fun runMdxNet(left: FloatArray, right: FloatArray): Pair<FloatArray, FloatArray> {
        val nSamples = min(left.size, right.size)
        val pad = N_FFT / 2
        val paddedLen = nSamples + 2 * pad
        val nFrames = ((paddedLen - N_FFT) / HOP_LENGTH) + 1

        val window = FloatArray(N_FFT) { i ->
            (0.5 * (1.0 - cos(2.0 * PI * i / N_FFT))).toFloat()
        }
        val chunkWin = FloatArray(DIM_T) { t ->
            (0.5 * (1.0 - cos(2.0 * PI * (t + 0.5) / DIM_T))).toFloat()
        }
        val fft = MixedRadix7680Fft()

        val env = OrtEnvironment.getEnvironment()
        val session = getOrCreateSession()
        val inputName = session.inputNames.first()
        val chunkShape = longArrayOf(1L, 4L, DIM_F.toLong(), DIM_T.toLong())
        val cStride = DIM_F * DIM_T

        // Reusable single-chunk buffers (constant memory regardless of song length)
        val inputBuf = FloatArray(4 * cStride)
        val tailLR = Array(DIM_T) { FloatArray(N_BINS - DIM_F) }
        val tailLI = Array(DIM_T) { FloatArray(N_BINS - DIM_F) }
        val tailRR = Array(DIM_T) { FloatArray(N_BINS - DIM_F) }
        val tailRI = Array(DIM_T) { FloatArray(N_BINS - DIM_F) }
        val workRe = FloatArray(N_FFT)
        val workIm = FloatArray(N_FFT)
        val frameOutRe = FloatArray(DIM_F)
        val frameOutIm = FloatArray(DIM_F)

        val outL = FloatArray(nSamples)
        val outR = FloatArray(nSamples)
        val winNorm = FloatArray(nSamples)

        val chunkStep = DIM_T / 2 // 50% overlap between chunks
        val nChunks = ((nFrames - 1) / chunkStep) + 1

        fun sampleAt(arr: FloatArray, paddedIdx: Int): Float {
            val orig = paddedIdx - pad
            return if (orig in 0 until nSamples) arr[orig] else 0f
        }

        for (chunkIdx in 0 until nChunks) {
            val startFrame = chunkIdx * chunkStep
            inputBuf.fill(0f)

            // 1. Forward STFT for only this chunk's frames
            for (t in 0 until DIM_T) {
                val frame = startFrame + t
                if (frame >= nFrames) break
                val offset = frame * HOP_LENGTH

                for (i in 0 until N_FFT) {
                    workRe[i] = sampleAt(left, offset + i) * window[i]
                    workIm[i] = 0f
                }
                fft.forward(workRe, workIm)
                for (b in 0 until DIM_F) {
                    val idx = b * DIM_T + t
                    inputBuf[idx] = workRe[b]
                    inputBuf[cStride + idx] = workIm[b]
                }
                val tLR = tailLR[t]
                val tLI = tailLI[t]
                for (b in DIM_F until N_BINS) {
                    val k = b - DIM_F
                    tLR[k] = workRe[b]
                    tLI[k] = workIm[b]
                }

                for (i in 0 until N_FFT) {
                    workRe[i] = sampleAt(right, offset + i) * window[i]
                    workIm[i] = 0f
                }
                fft.forward(workRe, workIm)
                for (b in 0 until DIM_F) {
                    val idx = b * DIM_T + t
                    inputBuf[2 * cStride + idx] = workRe[b]
                    inputBuf[3 * cStride + idx] = workIm[b]
                }
                val tRR = tailRR[t]
                val tRI = tailRI[t]
                for (b in DIM_F until N_BINS) {
                    val k = b - DIM_F
                    tRR[k] = workRe[b]
                    tRI[k] = workIm[b]
                }
            }

            // 2. Run ONNX Runtime inference on this chunk
            OnnxTensor.createTensor(env, FloatBuffer.wrap(inputBuf), chunkShape).use { inTensor ->
                session.run(mapOf(inputName to inTensor)).use { results ->
                    val outFloats = (results[0] as OnnxTensor).floatBuffer

                    // 3. Inverse STFT and overlap-add directly into outL / outR
                    for (t in 0 until DIM_T) {
                        val frame = startFrame + t
                        if (frame >= nFrames) break
                        val cw = chunkWin[t]
                        val offset = frame * HOP_LENGTH

                        // Left channel
                        for (b in 0 until DIM_F) {
                            val idx = b * DIM_T + t
                            frameOutRe[b] = outFloats.get(idx)
                            frameOutIm[b] = outFloats.get(cStride + idx)
                        }
                        fillHermitianChunk(frameOutRe, frameOutIm, tailLR[t], tailLI[t], COMPENSATION, workRe, workIm)
                        fft.inverse(workRe, workIm)
                        for (i in 0 until N_FFT) {
                            val orig = offset + i - pad
                            if (orig in 0 until nSamples) {
                                val w = window[i] * cw
                                outL[orig] += workRe[i] * w
                                winNorm[orig] += window[i] * w
                            }
                        }

                        // Right channel
                        for (b in 0 until DIM_F) {
                            val idx = b * DIM_T + t
                            frameOutRe[b] = outFloats.get(2 * cStride + idx)
                            frameOutIm[b] = outFloats.get(3 * cStride + idx)
                        }
                        fillHermitianChunk(frameOutRe, frameOutIm, tailRR[t], tailRI[t], COMPENSATION, workRe, workIm)
                        fft.inverse(workRe, workIm)
                        for (i in 0 until N_FFT) {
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
        for (b in 1 until DIM_F) {
            val r = outRe[b] * scale
            val imVal = outIm[b] * scale
            re[b] = r
            im[b] = imVal
            re[N_FFT - b] = r
            im[N_FFT - b] = -imVal
        }
        for (b in DIM_F until N_BINS - 1) {
            val k = b - DIM_F
            val r = tailRe[k]
            val imVal = tailIm[k]
            re[b] = r
            im[b] = imVal
            re[N_FFT - b] = r
            im[N_FFT - b] = -imVal
        }
        val last = N_BINS - 1 - DIM_F
        re[N_BINS - 1] = tailRe[last]
        im[N_BINS - 1] = 0f
    }

    private fun fillHermitian(
        outRe: FloatArray,
        outIm: FloatArray,
        mixRe: FloatArray,
        mixIm: FloatArray,
        scale: Float,
        re: FloatArray,
        im: FloatArray,
    ) {
        re[0] = outRe[0] * scale
        im[0] = 0f
        for (b in 1 until DIM_F) {
            val r = outRe[b] * scale
            val imVal = outIm[b] * scale
            re[b] = r
            im[b] = imVal
            re[N_FFT - b] = r
            im[N_FFT - b] = -imVal
        }
        // Above DIM_F keep gentle mix tail so cymbals stay crisp.
        for (b in DIM_F until N_BINS - 1) {
            val r = mixRe[b]
            val imVal = mixIm[b]
            re[b] = r
            im[b] = imVal
            re[N_FFT - b] = r
            im[N_FFT - b] = -imVal
        }
        re[N_BINS - 1] = mixRe[N_BINS - 1]
        im[N_BINS - 1] = 0f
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
                        bb.int // byteRate
                        bb.short // blockAlign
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
            out.writeShort(java.lang.Short.reverseBytes(1).toInt()) // PCM
            out.writeShort(java.lang.Short.reverseBytes(2).toInt()) // stereo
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

    /**
     * Exact mixed-radix FFT for `N = 7680 = 512 * 15` (Cooley-Tukey decomposition with 15 sub-FFTs
     * of length 512 followed by a 15-point DFT combine). Zero external dependencies.
     */
    private class MixedRadix7680Fft {
        private val n1 = 512
        private val n2 = 15
        private val n = N_FFT // 7680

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
            // Step 1: 15 sub-FFTs of size 512 (stride 15)
            for (m in 0 until n2) {
                for (j in 0 until n1) {
                    val src = j * n2 + m
                    subRe[j] = re[src]
                    subIm[j] = im[src]
                }
                fft512(subRe, subIm, inverse)
                val base = m * n1
                for (k in 0 until n1) {
                    tmpRe[base + k] = subRe[k]
                    tmpIm[base + k] = subIm[k]
                }
            }

            // Step 2: twiddle + 15-point DFT combine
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

        private fun fft512(re: FloatArray, im: FloatArray, inverse: Boolean) {
            // Bit-reversal permutation
            var j = 0
            for (i in 1 until n1) {
                var bit = n1 shr 1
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
            while (len <= n1) {
                val half = len shr 1
                val ang = sign / len
                val wLenR = cos(ang).toFloat()
                val wLenI = sin(ang).toFloat()
                var i = 0
                while (i < n1) {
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
}