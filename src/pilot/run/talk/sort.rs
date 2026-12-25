//! What the person means with words said while a task goes on. Only clear cases are told
//! apart here, at once and without a model; the task's own next turn sees to the rest.

use super::super::side::screen::needs_screen;
use crate::pilot::command::instant::bare;
use crate::pilot::gate::{has, words};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Meant {
    /// "Okay", "hmm": nothing has to be done or said.
    Nothing,
    Thanks,
    /// Whether anybody is there.
    Here,
    /// How far the task is.
    Progress,
    /// Something is wrong, without saying what.
    Wrong,
    /// Leave the task.
    Drop,
    /// Leave what waits, not the task.
    Forget,
    /// Do this now, then go on with the task.
    First(String),
    /// Do this after the task.
    Later(String),
    /// A question or work in the background, which needs no screen and nothing of the task.
    Beside(String),
    /// Something about the task is wanted differently.
    Change,
    /// The model decides, in the next turn of the task.
    Open,
}

const NOTHING: &str = "ok|okay|okay okay|yes|yeah|yep|hmm|hm|mm|uh huh|good|great|nice|cool|\
perfect|awesome|very good|very nice|fine|alright|all right|right|i see|got it|sounds good|oh|\
wow|haan|ha|haan ji|ji|ji haan|accha|acha|achha|badhiya|bahut badhiya|theek hai|thik hai|theek|\
sahi hai|sahi|हाँ|हां|जी|अच्छा|ठीक है|ठीक|बढ़िया|बहुत बढ़िया|सही है";
const THANKS: &str = "thanks|thank you|thank you so much|thank you very much|thanks a lot|\
many thanks|thanks aureo|thank you aureo|good job|well done|great job|nice work|good work|\
you are great|you're great|shukriya|bahut shukriya|dhanyavaad|dhanyawad|dhanyavad|\
thank you ji|शुक्रिया|बहुत शुक्रिया|धन्यवाद|थैंक यू|थैंक्स|शाबाश";
const HERE: &str = "hello|hi|hey|hello hello|are you there|are you still there|you there|\
can you hear me|do you hear me|suno|sun rahe ho|sunte ho|kya sun rahe ho|namaste|हैलो|हेलो|\
सुनो|सुन रहे हो|नमस्ते";
const PROGRESS: &str = "what are you doing|what are you doing right now|what are you up to|\
what are you doing there|what's happening|what is happening|what's going on|what is going on|\
where are you|where are we|how far|how far are you|how far along are you|how far did you get|\
how is it going|how's it going|how is it going so far|how much longer|how long will it take|\
how long will this take|how much is left|how much more|are you done|are you done yet|\
are you ready|are you finished|is it done|is it done yet|is it ready|is it ready yet|\
did you do it|did it work|have you done it|have you finished|status|what's the status|\
what is the status|progress|any progress|what have you done|what have you done so far|\
what did you do so far|what is taking so long|why is it taking so long|\
kya kar rahe ho|abhi kya kar rahe ho|tum kya kar rahe ho|aap kya kar rahe ho|\
aap kya kar rahe hain|kya chal raha hai|kya ho raha hai|kaisa chal raha hai|\
kaam kaisa chal raha hai|kitna hua|kitna ho gaya|ho gaya|ho gaya kya|kya ho gaya|\
kaam ho gaya|kaam ho gaya kya|kitna time lagega|kitna time aur lagega|kitni der|\
kitni der lagegi|kitni der aur|aur kitna time|kahan tak hua|kahan tak pahuche|\
kahan tak pahunche|\
क्या कर रहे हो|अभी क्या कर रहे हो|आप क्या कर रहे हैं|क्या चल रहा है|क्या हो रहा है|\
कैसा चल रहा है|कितना हुआ|कितना हो गया|हो गया|हो गया क्या|काम हो गया|काम हो गया क्या|\
कितना समय लगेगा|कितनी देर|कितनी देर लगेगी|कहाँ तक हुआ|कहां तक हुआ|कहाँ तक पहुँचे";
const WRONG: &str = "no|no no|no no no|nope|wrong|that's wrong|that is wrong|this is wrong|\
that's not right|that is not right|not that|not this|not that one|not this one|oh no|\
that's not it|you are wrong|not like that|\
nahi|nahin|nahi nahi|galat|galat hai|yeh galat hai|ye galat hai|yeh nahi|ye nahi|woh nahi|\
aise nahi|नहीं|नहीं नहीं|गलत|गलत है|ये नहीं|यह नहीं|वो नहीं|ऐसे नहीं";
const DROP: &str = "never mind|nevermind|never mind that|forget it|forget about it|forget that|\
leave it|leave that|let it be|drop it|stop that|stop this|stop everything|stop working|\
stop the task|cancel that|cancel this|cancel everything|cancel the task|abort|\
don't do it|do not do it|you can stop|please stop it|\
rehne do|rehne do na|chhodo|chodo|chhod do|chod do|jaane do|jane do|cancel karo|cancel kar do|\
mat karo|yeh mat karo|ye mat karo|band kar do|\
छोड़ो|छोड़ दो|जाने दो|मत करो|कैंसल करो|कैंसिल करो|बंद कर दो";
const FORGET: &str = "forget the rest|leave the rest|only this|just this|nothing after that|\
nothing after this|clear the list|clear the queue|baaki rehne do|baki rehne do|bas yahi karo|\
sirf yahi karo|बाकी रहने दो|बस यही करो";

/// Words before an order that comes first, and after one.
const FIRST: &str = "but first|wait first|no first|no wait first|first|before that|\
before you do that|do this first|lekin pehle|par pehle|arre pehle|ruko pehle|nahi pehle|\
usse pehle|isse pehle|pehle|लेकिन पहले|पर पहले|रुको पहले|उससे पहले|इससे पहले|पहले";
const FIRST_AFTER: &str = "first|before that|pehle|pehle karo|पहले|पहले करो";
/// After "first" these name one of several things, and ask for no order.
const COUNTED: &str = "one|ones|option|result|item|link|video|song|page|name|row|two|three|of|\
wala|wali|waala|vala|vali|jaisa|class|aid|वाला|वाली|जैसा";
const LATER: &str = "and then|then|and after that|after that|after this|afterwards|and afterwards|\
when you are done|when you're done|when that is done|when that's done|when this is done|\
when it is done|when it's done|once you are done|once you're done|once that is done|\
once that's done|once it is done|once it's done|once done|when done|\
aur uske baad|uske baad|iske baad|aur phir|phir|baad mein|baad me|ho jaye to|ho jaaye to|\
और उसके बाद|उसके बाद|इसके बाद|और फिर|फिर|बाद में";
const LATER_AFTER: &str = "after that|after this|afterwards|when you are done|when you're done|\
when that's done|when that is done|when it's done|once you're done|uske baad|iske baad|\
baad mein|baad me|उसके बाद|इसके बाद|बाद में";
/// Words that only tie a sentence to the one before.
const TIES: &str = "and also|oh and|ok and|okay and|and|also|by the way|btw|oh|so|um|uh|well|\
aur haan|aur ek baat|aur|accha|acha|achha|waise|arre|और हाँ|और हां|और|अच्छा|वैसे|अरे";
/// Words a sentence begins with that wants something of the task differently.
const CHANGES: &str = "no|nope|not|don't|do not|actually|i mean|i meant|sorry|make it|make that|\
make them|make this|change|use|add|put|with|without|but|only|just|wait no|wait|yes but|ok but|\
okay but|yes and|instead|rather|better|the other|the second|the third|the last|the first|\
the next|try|choose|pick|select|take the|skip|remove|\
nahi|nahin|mat|matlab|mera matlab|balki|sirf|isme|ismein|usme|usmein|haan lekin|haan par|\
lekin|par|jodo|\
नहीं|मत|मतलब|मेरा मतलब|बल्कि|सिर्फ|सिर्फ़|इसमें|उसमें|लेकिन|पर|हाँ लेकिन|हां लेकिन";
/// Words anywhere in such a sentence.
const CHANGED: &str = "instead|rather than|not the|ki jagah|ke badle|ke bajay|ki bajay|wala|wali|\
waala|की जगह|के बदले|के बजाय|वाला|वाली";
/// Words a question of its own begins with.
const QUESTION: &str = "what|what's|who|who's|when|where|where's|why|how|how's|which|is|are|\
does|did|explain|define|translate|calculate|tell";
const QUESTION_HINDI: &str = "kya|kaun|kab|kahan|kyun|kaise|kaisa|kitna|kitne|kitni|\
क्या|कौन|कब|कहां|कहाँ|क्यों|कैसे|कैसा|कितना|कितने|कितनी";
/// Work that goes on in the background.
const MAKING: &str = "make a|make an|make me a|make me an|create a|create an|build a|build an|\
write a|develop a";
/// Words that point at the task, at what was said before or at Pilot itself.
const POINTS: &str = "it|its|it's|that|this|these|those|them|they|you|your|he|she|his|her|him|\
one|ones|there|else|more|other|again|also|too|yet|still|\
tum|tumne|tumhara|aap|aapne|aapka|yeh|ye|woh|wo|usme|isme|ise|iska|iski|uska|uski|unka|wahan|\
yahan|aur|\
तुम|आप|आपने|यह|ये|वह|वो|इसका|इसकी|उसका|उसकी|वहाँ|वहां|यहाँ|यहां|और";

/// A comma up to here only parts the first word from the rest.
const SHORT: usize = 8;

fn is(s: &str, phrases: &str) -> bool {
    phrases.split('|').any(|p| p == s)
}

/// What follows one of the phrases at the start, the longest that fits.
fn after<'a>(said: &'a str, phrases: &str) -> Option<&'a str> {
    let lower = said.to_lowercase();
    let found = phrases
        .split('|')
        .filter(|p| {
            let rest = lower.strip_prefix(p);
            rest.is_some_and(|r| r.is_empty() || r.starts_with([' ', ',', ':', '.', '-']))
        })
        .max_by_key(|p| p.len())?;
    let rest = said.get(found.len()..)?;
    let rest = rest.trim_start_matches([' ', ',', ':', '.', '-']).trim();
    (!rest.is_empty()).then_some(rest)
}

/// What stands before one of the phrases at the end.
fn before<'a>(said: &'a str, phrases: &str) -> Option<&'a str> {
    let said = said.trim_end_matches(['.', '!', '?', '\u{964}', ' ']);
    let lower = said.to_lowercase();
    let found = phrases
        .split('|')
        .filter(|p| {
            lower
                .strip_suffix(p)
                .is_some_and(|r| r.ends_with([' ', ',']))
        })
        .max_by_key(|p| p.len())?;
    let rest = said.get(..said.len().checked_sub(found.len())?)?;
    let rest = rest.trim_end_matches([' ', ',']);
    (!rest.is_empty()).then_some(rest)
}

/// Without "and also", "by the way" and the like.
pub fn untied(said: &str) -> &str {
    let mut said = said.trim();
    while let Some(rest) = after(said, TIES) {
        said = rest;
    }
    said
}

/// A question or work that stands for itself, so it can be seen to while the task goes on.
fn stands_alone(said: &str) -> bool {
    let all = words(said);
    let first = all.first().map(String::as_str).unwrap_or_default();
    let to_me = first != "tell" || all.get(1).is_some_and(|w| w == "me");
    let asks = is(first, QUESTION) || has(&all, QUESTION_HINDI) || after(said, MAKING).is_some();
    asks && to_me && all.len() > 2 && !has(&all, POINTS) && !needs_screen(said)
}

pub fn sort(said: &str) -> Meant {
    let mut said = said.replace('\u{2019}', "'");
    // "Wait, first ..." is the same with and without its comma.
    if let Some(at) = said.find(',').filter(|at| *at <= SHORT) {
        said.remove(at);
    }
    let s = bare(&said);
    for (phrases, meant) in [
        (NOTHING, Meant::Nothing),
        (THANKS, Meant::Thanks),
        (HERE, Meant::Here),
        (PROGRESS, Meant::Progress),
        (WRONG, Meant::Wrong),
        (DROP, Meant::Drop),
        (FORGET, Meant::Forget),
    ] {
        if is(&s, phrases) {
            return meant;
        }
    }
    let own = untied(&said);
    if is(&bare(own), PROGRESS) {
        return Meant::Progress;
    }
    let names_one = |rest: &str| {
        let first = words(rest).into_iter().next().unwrap_or_default();
        is(&first, COUNTED)
    };
    if let Some(rest) = after(own, FIRST).filter(|r| !names_one(r)) {
        return Meant::First(rest.to_string());
    }
    // "Phir se" is once more, not after that.
    let once_more = |r: &str| r == "se" || r.starts_with("se ") || r.starts_with("से");
    if let Some(rest) = after(own, LATER).filter(|r| !once_more(r)) {
        return Meant::Later(rest.to_string());
    }
    if let Some(rest) = before(own, LATER_AFTER) {
        return Meant::Later(rest.to_string());
    }
    if after(own, CHANGES).is_some() || has(&words(own), CHANGED) {
        return Meant::Change;
    }
    if let Some(rest) = before(own, FIRST_AFTER).filter(|r| words(r).len() > 1) {
        // "Do that first" can only be told from what was said before.
        if !has(&words(rest), "that|this|it") {
            return Meant::First(rest.to_string());
        }
    }
    if stands_alone(own) {
        return Meant::Beside(own.to_string());
    }
    Meant::Open
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_words_are_sorted_at_once() {
        for (said, meant) in [
            ("Okay.", Meant::Nothing),
            ("theek hai", Meant::Nothing),
            ("thank you so much!", Meant::Thanks),
            ("शुक्रिया", Meant::Thanks),
            ("hello?", Meant::Here),
            ("what are you doing?", Meant::Progress),
            ("and how far are you", Meant::Progress),
            ("kya kar rahe ho", Meant::Progress),
            ("कितना हुआ", Meant::Progress),
            ("no no", Meant::Wrong),
            ("galat hai", Meant::Wrong),
            ("never mind", Meant::Drop),
            ("Rehne do", Meant::Drop),
            ("छोड़ो", Meant::Drop),
            ("forget the rest", Meant::Forget),
        ] {
            assert_eq!(sort(said), meant, "{said}");
        }
    }

    #[test]
    fn changes_of_the_task_are_known() {
        for said in [
            "no, the blue one",
            "No, make it 7",
            "make it 7 instead",
            "also add milk",
            "use WhatsApp instead",
            "actually send it to Ravi",
            "the second one",
            "nahi, neela wala",
            "WhatsApp ki jagah SMS karo",
            "नहीं, नीला वाला",
            "yes but say tomorrow",
            "don't send it",
        ] {
            assert_eq!(sort(said), Meant::Change, "{said}");
        }
    }

    #[test]
    fn what_comes_first_and_what_comes_after() {
        let first = |s: &str| Meant::First(s.into());
        let later = |s: &str| Meant::Later(s.into());
        for (said, meant) in [
            ("first turn on the torch", first("turn on the torch")),
            ("Wait, first call Mum", first("call Mum")),
            ("no, first open Maps", first("open Maps")),
            ("pehle Ravi ko call karo", first("Ravi ko call karo")),
            ("पहले टॉर्च जलाओ", first("टॉर्च जलाओ")),
            ("call Mum first", first("call Mum")),
            ("torch jalao pehle", first("torch jalao")),
            ("then open YouTube", later("open YouTube")),
            ("after that, call Ravi", later("call Ravi")),
            ("call Ravi after that", later("call Ravi")),
            ("uske baad gaana chalao", later("gaana chalao")),
            ("उसके बाद रवि को कॉल करो", later("रवि को कॉल करो")),
        ] {
            assert_eq!(sort(said), meant, "{said}");
        }
        for said in ["first one", "pehla wala", "phir se karo", "do that first"] {
            let meant = sort(said);
            let right = matches!(meant, Meant::Open | Meant::Change);
            assert!(right, "{said}: {meant:?}");
        }
    }

    #[test]
    fn a_question_of_its_own_runs_beside() {
        for (said, own) in [
            (
                "and also what's the weather in Delhi",
                "what's the weather in Delhi",
            ),
            ("who won the match yesterday", "who won the match yesterday"),
            ("aaj gold ka rate kya hai", "aaj gold ka rate kya hai"),
            ("make a website about cats", "make a website about cats"),
        ] {
            assert_eq!(sort(said), Meant::Beside(own.into()), "{said}");
        }
        // Only the task knows what these are about.
        for said in [
            "how much does it cost",
            "what is on the screen",
            "which one are you ordering",
            "is that the right address",
            "message Ravi that I am late",
            "tell him I am late",
            "the weather in Delhi tomorrow",
        ] {
            assert_eq!(sort(said), Meant::Open, "{said}");
        }
    }
}
