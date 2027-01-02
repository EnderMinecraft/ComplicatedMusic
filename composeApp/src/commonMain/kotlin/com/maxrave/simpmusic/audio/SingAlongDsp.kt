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

package com.maxrave.simpmusic.audio

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.maxrave.domain.data.player.SingAlongControl
import kotlin.math.PI
import kotlin.math.exp

/**
 * Shared state for the Sing-Along vocal attenuation dial (parity with desktopRust `SingAlongConfig`).
 *
 * [attenuation] spans `0f` (full original vocals) to `1f` (maximum center-vocal attenuation).
 * When [vocalBandOnly] is `true`, a 1-pole high-pass (~220 Hz) and low-pass (~4.2 kHz) split keeps
 * centered bass, kick drum, and high-frequency shimmer intact while attenuating the vocal band.
 */
object SingAlongState {
    private val _enabled = mutableStateOf(SingAlongControl.enabled)
    private val _attenuation = mutableFloatStateOf(SingAlongControl.attenuation)
    private val _vocalBandOnly = mutableStateOf(SingAlongControl.vocalBandOnly)

    var enabled: Boolean
        get() = _enabled.value
        set(value) {
            _enabled.value = value
            SingAlongControl.enabled = value
        }

    var attenuation: Float
        get() = _attenuation.floatValue
        set(value) {
            val clamped = value.coerceIn(0f, 1f)
            _attenuation.floatValue = clamped
            SingAlongControl.attenuation = clamped
        }

    var vocalBandOnly: Boolean
        get() = _vocalBandOnly.value
        set(value) {
            _vocalBandOnly.value = value
            SingAlongControl.vocalBandOnly = value
        }

    fun reset() {
        enabled = false
        attenuation = 0.65f
        vocalBandOnly = true
    }

    fun toJson(): String =
        """{
  "enabled": $enabled,
  "attenuation": $attenuation,
  "vocalBandOnly": $vocalBandOnly
}"""
}

/**
 * Real-time mid-side vocal attenuation DSP processor (pure Kotlin, zero platform dependencies).
 *
 * Ready to be called inside the Android Media3 `AudioProcessor`, iOS `AVAudioEngine` tap, or
 * desktop PCM audio callback whenever stereo PCM buffers are available:
 *
 * - Full-band mid-side:
 *   `mid = 0.5 * (L + R)`, `side = 0.5 * (L - R)`
 *   `midOut = mid * (1 - attenuation)`
 *   `L' = midOut + side`, `R' = midOut - side`
 *
 * - Vocal-band split (default):
 *   Splits `mid` into `low` (< ~220 Hz), `vocal` (~220 Hz–4.2 kHz), and `high` (> ~4.2 kHz)
 *   using lightweight 1-pole IIR filters, attenuating only `vocal` so kick drums and cymbals stay
 *   full and natural.
 */
class SingAlongDsp(
    sampleRateHz: Int = 44_100,
) {
    private var sampleRate: Float = sampleRateHz.coerceAtLeast(8_000).toFloat()
    private var lowCoeff: Float = 0f
    private var highCoeff: Float = 0f
    private var lowState: Float = 0f
    private var highState: Float = 0f

    init {
        recomputeCoeffs()
    }

    fun setSampleRate(sampleRateHz: Int) {
        val next = sampleRateHz.coerceAtLeast(8_000).toFloat()
        if (next != sampleRate) {
            sampleRate = next
            recomputeCoeffs()
            reset()
        }
    }

    fun reset() {
        lowState = 0f
        highState = 0f
    }

    private fun recomputeCoeffs() {
        lowCoeff = exp((-2.0 * PI * LOW_CUT_HZ) / sampleRate).toFloat()
        highCoeff = exp((-2.0 * PI * HIGH_CUT_HZ) / sampleRate).toFloat()
    }

    /**
     * Processes interleaved stereo floating-point samples `[L0, R0, L1, R1, ...]` in place.
     */
    fun processStereoFloat(
        samples: FloatArray,
        sampleCount: Int = samples.size,
        attenuation: Float = if (SingAlongState.enabled) SingAlongState.attenuation else 0f,
        vocalBandOnly: Boolean = SingAlongState.vocalBandOnly,
    ) {
        val amount = attenuation.coerceIn(0f, 1f)
        if (amount <= 0.0001f) return
        val keep = 1f - amount
        val frames = sampleCount / 2
        var i = 0
        repeat(frames) {
            val l = samples[i]
            val r = samples[i + 1]
            val mid = 0.5f * (l + r)
            val side = 0.5f * (l - r)
            val midOut =
                if (vocalBandOnly) {
                    lowState = lowCoeff * lowState + (1f - lowCoeff) * mid
                    highState = highCoeff * highState + (1f - highCoeff) * mid
                    val low = lowState
                    val high = mid - highState
                    val vocal = mid - low - high
                    low + high + vocal * keep
                } else {
                    mid * keep
                }
            // Mild makeup gain compensation capped to avoid clipping on wide mixes.
            samples[i] = (midOut + side).coerceIn(-1f, 1f)
            samples[i + 1] = (midOut - side).coerceIn(-1f, 1f)
            i += 2
        }
    }

    /**
     * Processes interleaved 16-bit signed stereo PCM `[L0, R0, L1, R1, ...]` in place.
     */
    fun processInterleavedPcm16(
        samples: ShortArray,
        sampleCount: Int = samples.size,
        attenuation: Float = if (SingAlongState.enabled) SingAlongState.attenuation else 0f,
        vocalBandOnly: Boolean = SingAlongState.vocalBandOnly,
    ) {
        val amount = attenuation.coerceIn(0f, 1f)
        if (amount <= 0.0001f) return
        val keep = 1f - amount
        val frames = sampleCount / 2
        var i = 0
        repeat(frames) {
            val l = samples[i] * PCM16_INV
            val r = samples[i + 1] * PCM16_INV
            val mid = 0.5f * (l + r)
            val side = 0.5f * (l - r)
            val midOut =
                if (vocalBandOnly) {
                    lowState = lowCoeff * lowState + (1f - lowCoeff) * mid
                    highState = highCoeff * highState + (1f - highCoeff) * mid
                    val low = lowState
                    val high = mid - highState
                    val vocal = mid - low - high
                    low + high + vocal * keep
                } else {
                    mid * keep
                }
            val outL = ((midOut + side).coerceIn(-1f, 1f) * 32767f).toInt().toShort()
            val outR = ((midOut - side).coerceIn(-1f, 1f) * 32767f).toInt().toShort()
            samples[i] = outL
            samples[i + 1] = outR
            i += 2
        }
    }

    companion object {
        private const val LOW_CUT_HZ = 220.0
        private const val HIGH_CUT_HZ = 4_200.0
        private const val PCM16_INV = 1f / 32768f
    }
}
