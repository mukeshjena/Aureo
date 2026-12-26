package com.k2fsa.sherpa.onnx

// The classes that libsherpa-onnx-jni.so 1.13.8 reads by name to find spoken words, after the
// project's own KeywordSpotter.kt, OnlineStream.kt and OnlineRecognizer.kt
// (https://github.com/k2-fsa/sherpa-onnx, Apache-2.0). Names and types must stay as they are: the
// library looks them up, and a missing one makes it fail.

class FeatureConfig {
    @JvmField var sampleRate = 16000
    @JvmField var featureDim = 80
    @JvmField var dither = 0f
}

class QnnConfig {
    @JvmField var backendLib = ""
    @JvmField var contextBinary = ""
    @JvmField var systemLib = ""
}

class OnlineTransducerModelConfig {
    @JvmField var encoder = ""
    @JvmField var decoder = ""
    @JvmField var joiner = ""
    @JvmField var qnnConfig = QnnConfig()
}

class OnlineParaformerModelConfig {
    @JvmField var encoder = ""
    @JvmField var decoder = ""
}

class OnlineZipformer2CtcModelConfig {
    @JvmField var model = ""
}

class OnlineNeMoCtcModelConfig {
    @JvmField var model = ""
}

class OnlineToneCtcModelConfig {
    @JvmField var model = ""
}

class OnlineModelConfig {
    @JvmField var transducer = OnlineTransducerModelConfig()
    @JvmField var paraformer = OnlineParaformerModelConfig()
    @JvmField var zipformer2Ctc = OnlineZipformer2CtcModelConfig()
    @JvmField var neMoCtc = OnlineNeMoCtcModelConfig()
    @JvmField var toneCtc = OnlineToneCtcModelConfig()
    @JvmField var tokens = ""
    @JvmField var numThreads = 1
    @JvmField var debug = false
    @JvmField var provider = "cpu"
    @JvmField var modelType = ""
    @JvmField var modelingUnit = ""
    @JvmField var bpeVocab = ""
}

class KeywordSpotterConfig {
    @JvmField var featConfig = FeatureConfig()
    @JvmField var modelConfig = OnlineModelConfig()
    @JvmField var maxActivePaths = 4
    @JvmField var keywordsFile = ""
    @JvmField var keywordsScore = 1.5f
    @JvmField var keywordsThreshold = 0.25f
    @JvmField var numTrailingBlanks = 2
}

class KeywordSpotterResult(@JvmField val keyword: String, @JvmField val tokens: Array<String>, @JvmField val timestamps: FloatArray)

class OnlineStream(private var ptr: Long) {
    internal fun at() = ptr
    fun acceptWaveform(samples: FloatArray, sampleRate: Int) = acceptWaveform(ptr, samples, sampleRate)

    fun release() {
        if (ptr != 0L) delete(ptr)
        ptr = 0
    }

    private external fun acceptWaveform(ptr: Long, samples: FloatArray, sampleRate: Int)
    private external fun delete(ptr: Long)
}

/** Opened from files on the phone. */
class KeywordSpotter(config: KeywordSpotterConfig) {
    private var ptr: Long

    init {
        System.loadLibrary("sherpa-onnx-jni")
        ptr = newFromFile(config)
        require(ptr != 0L) { "the model could not be opened" }
    }

    fun createStream(): OnlineStream {
        val made = createStream(ptr, "")
        require(made != 0L) { "no stream" }
        return OnlineStream(made)
    }

    fun isReady(s: OnlineStream) = isReady(ptr, s.at())
    fun decode(s: OnlineStream) = decode(ptr, s.at())
    fun reset(s: OnlineStream) = reset(ptr, s.at())
    fun getResult(s: OnlineStream): KeywordSpotterResult = getResult(ptr, s.at())

    fun release() {
        if (ptr != 0L) delete(ptr)
        ptr = 0
    }

    private external fun delete(ptr: Long)
    private external fun newFromFile(config: KeywordSpotterConfig): Long
    private external fun createStream(ptr: Long, keywords: String): Long
    private external fun isReady(ptr: Long, streamPtr: Long): Boolean
    private external fun decode(ptr: Long, streamPtr: Long)
    private external fun reset(ptr: Long, streamPtr: Long)
    private external fun getResult(ptr: Long, streamPtr: Long): KeywordSpotterResult
}
