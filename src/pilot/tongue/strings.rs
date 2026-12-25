//! What Pilot says by itself, each in English, Hindi and Hinglish.

type Said = [&'static str; 3];

pub const CHECKING: Said = [
    "Let me check…",
    "एक पल, देखकर बताते हैं…",
    "Ek second, dekhkar batate hain…",
];
pub const OKAY: Said = ["Okay.", "ठीक है।", "Theek hai."];
pub const WAITING: Said = [
    "Okay, I am waiting. Say “go on” when you are ready.",
    "ठीक है, रुके हैं। तैयार हों तो “आगे बढ़ो” कहें।",
    "Theek hai, ruke hain. Ready ho to “aage badho” boliye.",
];
pub const ON_IT: Said = ["On it.", "अभी करते हैं।", "Abhi karte hain."];
pub const WELCOME: Said = ["You are welcome.", "कोई बात नहीं।", "Koi baat nahi."];
pub const HERE: Said = ["Yes, I am here.", "हाँ, सुन रहे हैं।", "Haan, sun rahe hain."];
pub const WHAT_ELSE: Said = [
    "Okay, I stopped there. What would you like instead?",
    "ठीक है, रुक गए। इसकी जगह क्या करें?",
    "Theek hai, ruk gaye. Iski jagah kya karein?",
];
pub const THAT_FIRST: Said = [
    "Okay, that first.",
    "ठीक है, पहले वह।",
    "Theek hai, pehle woh.",
];
pub const NEXT: Said = [
    "Okay, I will do that next.",
    "ठीक है, यह इसके बाद करेंगे।",
    "Theek hai, yeh iske baad karenge.",
];
pub const ONLY_THIS: Said = [
    "Okay, only this one.",
    "ठीक है, बस यही।",
    "Theek hai, bas yahi.",
];

// How far the task is. `{}` is a step or a wish.
pub const BEGINS: Said = [
    "I am on it, just getting started.",
    "काम अभी शुरू हुआ है।",
    "Kaam abhi shuru hua hai.",
];
pub const DOING: Said = [
    "Right now: {}.",
    "अभी चल रहा है: {}।",
    "Abhi chal raha hai: {}.",
];
pub const SO_FAR: Said = [
    "Still on it. So far: {}.",
    "काम चल रहा है। अब तक: {}।",
    "Kaam chal raha hai. Ab tak: {}.",
];
pub const THEN: Said = ["After that: {}.", "उसके बाद: {}।", "Uske baad: {}."];
pub const TIME: Said = ["It is {}.", "अभी {} बजे हैं।", "Abhi {} baje hain."];
pub const DATE: Said = ["Today is {}.", "आज {} है।", "Aaj {} hai."];
pub const SUM: Said = ["That is {}.", "{} होता है।", "{} hota hai."];
pub const BATTERY: Said = [
    "The battery is at {} percent.",
    "बैटरी {} प्रतिशत है।",
    "Battery {} percent hai.",
];
pub const CHARGING: Said = [
    "The battery is at {} percent and charging.",
    "बैटरी {} प्रतिशत है और चार्ज हो रही है।",
    "Battery {} percent hai aur charge ho rahi hai.",
];
pub const HELP: Said = [
    "Three kinds of things. Ask me anything: I look it up and answer. Give me work, such as making an app, a PDF or a spreadsheet: I do it in the background and tell you when it is ready. Or tell me what to do on the phone: open apps, play music, write messages, set alarms, change settings. You can also save a routine, such as the news every morning at eight.",
    "तीन तरह के काम। कुछ भी पूछिए, खोजकर जवाब मिलेगा। ऐप, PDF या स्प्रेडशीट बनवाइए, काम पीछे चलता रहेगा और तैयार होने पर बताया जाएगा। या फ़ोन पर काम कहिए: ऐप खोलना, गाना चलाना, मैसेज लिखना, अलार्म लगाना, सेटिंग बदलना। रोज़ के काम रूटीन में भी रख सकते हैं।",
    "Teen tarah ke kaam. Kuch bhi poochiye, search karke jawab milega. App, PDF ya spreadsheet banwaiye, kaam background mein chalega aur ready hone par bataya jayega. Ya phone par kaam boliye: app kholna, gaana chalana, message likhna, alarm lagana, settings badalna. Roz ke kaam routine mein bhi rakh sakte hain.",
];

// Work in the background. `{}` is the name of the project.
pub const STARTED: Said = [
    "I am on it. I will tell you when {} is ready.",
    "काम शुरू हो गया। {} तैयार होने पर बताया जाएगा।",
    "Kaam shuru ho gaya. {} ready hone par bata denge.",
];
pub const PASSED_ON: Said = [
    "Okay, I passed that on.",
    "ठीक है, बता दिया।",
    "Theek hai, bata diya.",
];
pub const READY: Said = [
    "{} is ready. Shall I open it?",
    "{} तैयार है। खोल दें?",
    "{} ready hai. Khol dein?",
];
pub const ENDED: Said = [
    "{} was stopped.",
    "{} का काम रोक दिया गया।",
    "{} ka kaam rok diya gaya.",
];
pub const PAUSED: Said = [
    "{} needs more steps than I may take at once. Say “tell it to go on”, or open it.",
    "{} में एक बार की सीमा से ज़्यादा काम है। आगे बढ़ाने को कहें, या खोलकर देखें।",
    "{} mein ek baar ki limit se zyada kaam hai. “Tell it to go on” boliye, ya kholkar dekhiye.",
];
pub const TROUBLE: Said = [
    "Something went wrong with {}. Open it to see what happened.",
    "{} में कुछ गड़बड़ हो गई। खोलकर देखें।",
    "{} mein kuch gadbad ho gayi. Kholkar dekhiye.",
];
pub const NO_WORK: Said = [
    "Nothing is running in the background.",
    "अभी पीछे कोई काम नहीं चल रहा।",
    "Abhi background mein koi kaam nahi chal raha.",
];
pub const STILL: Said = [
    "{} is still being worked on",
    "{} पर काम चल रहा है",
    "{} par kaam chal raha hai",
];
pub const IS_READY: Said = ["{} is ready.", "{} तैयार है।", "{} ready hai."];
pub const WAITS: Said = [
    "{} is waiting for your answer.",
    "{} आपके जवाब का इंतज़ार कर रहा है।",
    "{} aapke jawab ka wait kar raha hai.",
];
pub const MINUTES: Said = ["{} min so far", "{} मिनट हुए", "{} minute hue"];
pub const LATE: Said = [
    "That was settled already.",
    "वह तो हो चुका है।",
    "Woh to ho chuka hai.",
];

// Questions of the work, read out. `{name}` is the project and `{what}` what it is about.
pub const MAY_RUN: Said = [
    "{name} wants to run this command: {what}. Allow it?",
    "{name} यह कमांड चलाना चाहता है: {what}. चलने दें?",
    "{name} yeh command chalana chahta hai: {what}. Allow karein?",
];
pub const MAY_DELETE: Said = [
    "{name} wants to delete {what}. Allow it?",
    "{name} {what} हटाना चाहता है। हटाने दें?",
    "{name} {what} delete karna chahta hai. Allow karein?",
];
pub const MAY_CHANGE: Said = [
    "{name} wants to write the file {what}. Allow it? You can also say “allow all”.",
    "{name} फ़ाइल {what} लिखना चाहता है। लिखने दें? “सब करने दो” भी कह सकते हैं।",
    "{name} file {what} likhna chahta hai. Allow karein? “Sab allow karo” bhi bol sakte hain.",
];
pub const MAY_USE: Said = [
    "{name} wants to use the tool {what}. Allow it?",
    "{name} टूल {what} इस्तेमाल करना चाहता है। करने दें?",
    "{name} tool {what} use karna chahta hai. Allow karein?",
];
pub const ASKS: Said = [
    "{name} asks: {what}",
    "{name} पूछता है: {what}",
    "{name} poochta hai: {what}",
];
