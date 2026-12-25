package com.k2fsa.sherpa.onnx

// The few classes that libsherpa-onnx-jni.so 1.13.8 reads by name, after the project's own
// Tts.kt (https://github.com/k2-fsa/sherpa-onnx, Apache-2.0). Names and types must stay as they
// are: the library looks them up, and a missing one makes it fail.

class OfflineTtsVitsModelConfig {
    @JvmField var model = ""
    @JvmField var lexicon = ""
    @JvmField var tokens = ""
    @JvmField var dataDir = ""
    @JvmField var noiseScale = 0.667f
    @JvmField var noiseScaleW = 0.8f
    @JvmField var lengthScale = 1f
}

class OfflineTtsMatchaModelConfig {
    @JvmField var acousticModel = ""
    @JvmField var vocoder = ""
    @JvmField var lexicon = ""
    @JvmField var tokens = ""
    @JvmField var dataDir = ""
    @JvmField var noiseScale = 1f
    @JvmField var lengthScale = 1f
}

class OfflineTtsKokoroModelConfig {
    @JvmField var model = ""
    @JvmField var voices = ""
    @JvmField var tokens = ""
    @JvmField var dataDir = ""
    @JvmField var lexicon = ""
    @JvmField var lang = ""
    @JvmField var lengthScale = 1f
}

class OfflineTtsZipVoiceModelConfig {
    @JvmField var tokens = ""
    @JvmField var encoder = ""
    @JvmField var decoder = ""
    @JvmField var vocoder = ""
    @JvmField var dataDir = ""
    @JvmField var lexicon = ""
    @JvmField var featScale = 0.1f
    @JvmField var tShift = 0.5f
    @JvmField var targetRms = 0.1f
    @JvmField var guidanceScale = 1f
}

class OfflineTtsKittenModelConfig {
    @JvmField var model = ""
    @JvmField var voices = ""
    @JvmField var tokens = ""
    @JvmField var dataDir = ""
    @JvmField var lengthScale = 1f
}

class OfflineTtsPocketModelConfig {
    @JvmField var lmFlow = ""
    @JvmField var lmMain = ""
    @JvmField var encoder = ""
    @JvmField var decoder = ""
    @JvmField var textConditioner = ""
    @JvmField var vocabJson = ""
    @JvmField var tokenScoresJson = ""
    @JvmField var voiceEmbeddingCacheCapacity = 50
}

class OfflineTtsSupertonicModelConfig {
    @JvmField var durationPredictor = ""
    @JvmField var textEncoder = ""
    @JvmField var vectorEstimator = ""
    @JvmField var vocoder = ""
    @JvmField var ttsJson = ""
    @JvmField var unicodeIndexer = ""
    @JvmField var voiceStyle = ""
}

class OfflineTtsModelConfig {
    @JvmField var vits = OfflineTtsVitsModelConfig()
    @JvmField var matcha = OfflineTtsMatchaModelConfig()
    @JvmField var kokoro = OfflineTtsKokoroModelConfig()
    @JvmField var zipvoice = OfflineTtsZipVoiceModelConfig()
    @JvmField var kitten = OfflineTtsKittenModelConfig()
    @JvmField var pocket = OfflineTtsPocketModelConfig()
    @JvmField var supertonic = OfflineTtsSupertonicModelConfig()
    @JvmField var numThreads = 1
    @JvmField var debug = false
    @JvmField var provider = "cpu"
}

class OfflineTtsConfig {
    @JvmField var model = OfflineTtsModelConfig()
    @JvmField var ruleFsts = ""
    @JvmField var ruleFars = ""
    @JvmField var maxNumSentences = 1
    @JvmField var silenceScale = 0.2f
}

class GenerationConfig {
    @JvmField var silenceScale = 0.2f
    @JvmField var speed = 1f
    @JvmField var sid = 0
    @JvmField var referenceAudio: FloatArray? = null
    @JvmField var referenceSampleRate = 0
    @JvmField var referenceText: String? = null
    @JvmField var numSteps = 5
    @JvmField var extra: Map<String, String>? = null
}

/** Made by the library. */
class GeneratedAudio(@JvmField val samples: FloatArray, @JvmField val sampleRate: Int)

class OfflineTts(config: OfflineTtsConfig) {
    private var ptr = newFromFile(config)

    init {
        require(ptr != 0L) { "the voice could not be opened" }
    }

    fun generate(text: String, config: GenerationConfig): GeneratedAudio? {
        check(ptr != 0L)
        return generateWithConfigImpl(ptr, text, config, null)
    }

    fun release() {
        if (ptr != 0L) delete(ptr)
        ptr = 0L
    }

    private external fun newFromFile(config: OfflineTtsConfig): Long
    private external fun delete(ptr: Long)
    private external fun generateWithConfigImpl(
        ptr: Long, text: String, config: GenerationConfig, callback: ((FloatArray) -> Int)?,
    ): GeneratedAudio?

    private companion object {
        init {
            System.loadLibrary("sherpa-onnx-jni")
        }
    }
}
