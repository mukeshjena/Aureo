package PKG

import android.content.Context
import java.io.File

private const val MODEL = "https://huggingface.co/k2-fsa/ZipVoice/resolve/889dd609a42f0de9cf9aac335eae42677becb1b9/zipvoice_distill"
private const val SOUNDS = "https://huggingface.co/csukuangfj/vits-piper-en_US-amy-low/resolve/76da6ca287517a49f58b943c4c4fdb0c1e94d61f/espeak-ng-data"
private const val VOCODER = "https://github.com/k2-fsa/sherpa-onnx/releases/download/vocoder-models/vocos_24khz.onnx"
private const val HINDI = "https://huggingface.co/saryps-labs/pocket-tts-hindi/resolve/6bff9c1e776bb90c68dd05c2467c62d1ecdf1b51/onnx"

/** English: the ZipVoice model. */
object AureoVoiceFiles : AureoVoiceStore("aureo-voice-1", listOf(
        AureoVoicePart("tokens.txt", "$MODEL/tokens.txt", 2_570, "ce98c1afc5f7a20c2484dffdd68a1fff0a4a2cc707328833750c4476c37cdbda"),
        AureoVoicePart("espeak-ng-data/phontab", "$SOUNDS/phontab", 55_796, "886f3fa402cb0ba73d483aa8ad000af47a6b7cc06293c75a97913fba68a530f6"),
        AureoVoicePart("espeak-ng-data/phonindex", "$SOUNDS/phonindex", 39_074, "3ca7b8fa3b42624e4b0f152707e7a39245fce569aa99ea47c055d9e622fcf0c4"),
        AureoVoicePart("espeak-ng-data/phondata", "$SOUNDS/phondata", 550_424, "4e0288957874029a8c3c9f41a8f517ad4bf18127046decbdd4b9d1d6807ce3a3"),
        AureoVoicePart("espeak-ng-data/intonations", "$SOUNDS/intonations", 2_040, "3f8af65fd3eda9759a10f021d61361c120871f463515229c925995c7f90918cc"),
        AureoVoicePart("espeak-ng-data/en_dict", "$SOUNDS/en_dict", 166_944, "71bd330ba8a2e3e8076e631508208ef49449d6147c17b7bd2b4b1e1468292e35"),
        AureoVoicePart("espeak-ng-data/lang/gmw/en", "$SOUNDS/lang/gmw/en", 140, "4605d5330801de3641c6e366d15f129ea1f5ffbce8722642aba01ace07ab9c83"),
        AureoVoicePart("espeak-ng-data/lang/gmw/en-US", "$SOUNDS/lang/gmw/en-US", 257, "41534c2a22df5dd4f1052ff9e1a33a3ea7bff5a26b5c02bdad5ba8ddb7524704"),
        AureoVoicePart("encoder.onnx", "$MODEL/text_encoder_int8.onnx", 5_570_211, "f2de9a761a85e5ddd125dee6e05bad1c7ee92c11b83b4d775dab216a6aa41379"),
        AureoVoicePart("vocoder.onnx", VOCODER, 54_157_409, "bcb3b970e384161c4d634f0bb9e999ff1c471b34c9bc0b1049a5014065ed3cc0"),
        AureoVoicePart("decoder.onnx", "$MODEL/fm_decoder_int8.onnx", 124_657_100, "3cc2e08a96610d7ea1b227398e97cdbbe0414499741d3aec0b8113db2a2ab251"),
    )) {
    /** The word list of the engine, written anew so that it always belongs to this version. */
    fun words(c: Context): String {
        val file = File(path(c, "words.txt"))
        file.writeText(AureoVoiceWords.weak.entries.joinToString("\n", postfix = "\n") { it.key + " " + it.value })
        return file.absolutePath
    }
}

/** Hindi: Pocket TTS Hindi of Saryps Labs, CC-BY-4.0. It is fetched when Hindi is first spoken. */
object AureoVoiceHindiFiles : AureoVoiceStore("aureo-voice-hindi-1", listOf(
    AureoVoicePart("flow.onnx", "$HINDI/flow_lm_flow_int8.onnx", 9_935_594, "a48edf56bafc9874e053700a990395691def264bad0eb6cf152fd520a082545d"),
    AureoVoicePart("text.onnx", "$HINDI/text_conditioner.onnx", 16_388_310, "3f3d7744da63d975ecaf04f131eec28aea1f91dacd9b06a975c863e3391523e2"),
    AureoVoicePart("decoder.onnx", "$HINDI/mimi_decoder_int8.onnx", 22_616_918, "62f6540215bba4bd1ef6a55423999e2a18fab0d179ead5573edaedf5c8ab5e33", "hindi-decoder.patch", 22_617_786),
    AureoVoicePart("encoder.onnx", "$HINDI/mimi_encoder.onnx", 39_259_746, "f88ed9c97c61b7adf26c1f82a9468196dab5d67387e1332f3f08c720d86f11cd", "hindi-encoder.patch", 39_263_914),
    AureoVoicePart("main.onnx", "$HINDI/flow_lm_main_int8.onnx", 151_449_987, "f7592dfc5c74bea1b8d6c8e2d6839806d44d833c4995f6da5bb5bddc20857002", "hindi-main.patch", 151_451_291),
))
