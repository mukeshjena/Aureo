//! Reading roadmaps as models write them, well and badly.

use super::*;

const HEAD: &str = " title=\"C# from zero\" phase=\"1\" name=\"Basics\"";
const BODY: &str = "
phases: Basics | Objects | LINQ
# Variables
A variable has a **type**.

```csharp
# not a heading
int x = 1;
```

### Good to know
- [ ] Declare three variables
# 2. Loops
Use `for`.

? What does `var` do?
- [ ] Nothing
- [x] It lets the compiler find the type
- [ ] It makes a constant
! The type is fixed all the same.
? Which prints 1?
```csharp
Console.Write(x);
```
- A
- B
Answer: B
";

fn titles(r: &Roadmap) -> Vec<&str> {
    r.topics.iter().map(|t| t.title.as_str()).collect()
}

#[test]
fn a_phase_is_read() {
    let r = read(HEAD, BODY, true);
    assert_eq!(
        (r.title.as_str(), r.phase, r.name.as_str()),
        ("C# from zero", 1, "Basics")
    );
    assert_eq!(r.phases, ["Basics", "Objects", "LINQ"]);
    assert_eq!(titles(&r), ["Variables", "Loops"]);
    let body = &r.topics[0].body;
    assert!(body.starts_with("A variable") && body.contains("\n# not a heading\n"));
    assert!(body.contains("### Good to know") && body.ends_with("three variables"));
    assert_eq!(r.topics[1].body, "Use `for`.");
    assert_eq!(r.quiz.len(), 2);
    let q = &r.quiz[0];
    assert_eq!((q.options.len(), q.right.as_slice()), (3, [1].as_slice()));
    assert_eq!(q.why, "The type is fixed all the same.");
    assert!(r.quiz[1].question.contains("Console.Write(x);"));
    assert_eq!(r.quiz[1].right, [1]);
    assert_eq!((r.next_phase(), r.phase_name(2)), (Some(2), "Objects"));
}

#[test]
fn it_grows_while_it_arrives_and_never_shows_its_marks() {
    let (mut topics, mut quiz) = (0, 0);
    for cut in 0..=BODY.len() {
        let r = read(HEAD, &BODY[..cut], false);
        assert!(
            r.topics.len() >= topics && r.quiz.len() >= quiz,
            "{cut}: {r:?}"
        );
        (topics, quiz) = (r.topics.len(), r.quiz.len());
        assert!(!r.intro.contains(['|', '#']), "{cut}: {}", r.intro);
        assert!(titles(&r).iter().all(|t| !t.starts_with('#')), "{cut}");
        assert!(
            r.phases.len() == 1 || r.phases.len() == 3,
            "{cut}: {:?}",
            r.phases
        );
    }
    assert_eq!((topics, quiz), (2, 2));
}

#[test]
fn other_ways_of_writing_it_are_understood() {
    let text = "**Phases:**
1. Phase 1: Basics
2. **Objects**

# Phase 1: Basics
## Topic 1: Values
text
## Topic 2: Types
more
## Quiz
**Q1:** Which one?
A) one
B) two (correct)
**Explanation:** two it is
Question 2: And now?
* [x] yes
* [ ] no
";
    let r = read(" title='T' phase=1", text, true);
    assert_eq!(r.phases, ["Basics", "Objects"]);
    assert_eq!(
        (titles(&r), r.name.as_str()),
        (vec!["Values", "Types"], "Basics")
    );
    assert_eq!(r.quiz[0].options, ["one", "two"]);
    assert_eq!(
        (r.quiz[0].right.as_slice(), r.quiz[0].why.as_str()),
        ([1].as_slice(), "two it is")
    );
    assert_eq!(r.quiz[1].right, [0]);
    let german = read(HEAD, "Phasen: Eins | Zwei\n# A\nx", true);
    assert_eq!(german.phases, ["Eins", "Zwei"]);
}

#[test]
fn a_first_topic_with_parts_stays_one_topic() {
    let r = read(
        HEAD,
        "# Values\n## What is one\nx\n## Kinds\ny\n# Loops\nz",
        true,
    );
    assert_eq!(titles(&r), ["Values", "Loops"]);
    assert!(r.topics[0].body.starts_with("## What is one"));
}

#[test]
fn what_cannot_be_asked_stays_as_text() {
    let r = read(HEAD, "# A\nx\n? Why is that?\n- one\n- two\n", true);
    assert!(r.quiz.is_empty());
    assert!(r.topics[0].body.ends_with("Why is that?\n- one\n- two"));
    // The operator is no question.
    let r = read(HEAD, "# A\n?? gives a default\n", true);
    assert_eq!(r.topics[0].body, "?? gives a default");
}

#[test]
fn missing_values_are_filled_in() {
    let r = read("", "- **Values**: numbers\n- Loops: again\n", true);
    assert_eq!((r.phase, titles(&r)), (1, vec!["Values", "Loops"]));
    assert_eq!(r.topics[0].body, "numbers");
    assert_eq!((r.phases.len(), r.next_phase()), (1, None));
    let r = read(" title=\"T\" name=\"B\"", "phases: A, B, C\n# x\ny", true);
    assert_eq!((r.phase, r.next_phase()), (2, Some(3)));
    let r = read(
        " title=\"T\" phase=\"2 of 4\" name=\"B\" phases=\"4\"",
        "# x\ny",
        true,
    );
    assert_eq!(
        (r.phases.len(), r.phase_name(2), r.phase_name(3)),
        (4, "B", "")
    );
    assert!(read(HEAD, "", true).topics.is_empty());
}

#[test]
fn phases_of_one_course_belong_together() {
    let one = read(HEAD, BODY, true);
    let two = read(" title=\"C#: From Zero!\" phase=\"2\"", "# x\ny", true);
    assert!(one.same_course(&two));
    let other = read(" title=\"Rust\" phase=\"2\"", "# x\ny", true);
    assert!(!one.same_course(&other));
}
