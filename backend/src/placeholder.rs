//! Placeholders in phrases (concept, S7).
//!
//! `{Name}` stands for the student, `{seinen/ihren}` for the form that fits
//! "er" or "sie". A third form, `{seinen/ihren/den}`, is for students who are
//! only called by their first name.

use crate::entity::student::FormOfAddress;

const NAME: &str = "Name";

/// A phrase, split at its placeholders.
#[derive(Debug, PartialEq, Eq)]
pub struct Template<'a>(Vec<Part<'a>>);

#[derive(Debug, PartialEq, Eq)]
enum Part<'a> {
    Text(&'a str),
    Name,
    Forms {
        he: &'a str,
        she: &'a str,
        name_only: Option<&'a str>,
    },
}

/// Splits a phrase. The error is a German explanation.
pub fn parse(text: &str) -> Result<Template<'_>, String> {
    let mut parts = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find(['{', '}']) {
        if rest[start..].starts_with('}') {
            return Err("Vor einer schließenden Klammer „}“ fehlt die öffnende.".to_owned());
        }
        let inside = &rest[start + 1..];
        let end = inside
            .find(['{', '}'])
            .filter(|&end| inside[end..].starts_with('}'))
            .ok_or("Nach einer öffnenden Klammer „{“ fehlt die schließende.")?;
        if start > 0 {
            parts.push(Part::Text(&rest[..start]));
        }
        parts.push(parse_placeholder(&inside[..end])?);
        rest = &inside[end + 1..];
    }
    if !rest.is_empty() {
        parts.push(Part::Text(rest));
    }
    Ok(Template(parts))
}

fn parse_placeholder(inside: &str) -> Result<Part<'_>, String> {
    if inside.trim() == NAME {
        return Ok(Part::Name);
    }
    let forms: Vec<_> = inside.split('/').map(str::trim).collect();
    let (he, she, name_only) = match forms[..] {
        [he, she] => (he, she, None),
        [he, she, name_only] => (he, she, Some(name_only)),
        _ => {
            return Err(format!(
                "Den Platzhalter „{{{inside}}}“ kennt florg nicht. Möglich sind {{Name}} und \
                 zwei oder drei Formen wie {{seinen/ihren}}."
            ));
        }
    };
    // One form may be empty, as in "Schüler{/in}".
    if he.is_empty() && she.is_empty() {
        return Err(format!("Im Platzhalter „{{{inside}}}“ fehlen die Formen."));
    }
    Ok(Part::Forms { he, she, name_only })
}

/// Whether the next word starts a sentence.
fn at_sentence_start(before: &str) -> bool {
    let before = before.trim_end();
    before.is_empty() || before.ends_with(['.', '!', '?'])
}

impl Template<'_> {
    /// Fills in the placeholders. `named` tells whether the report text has
    /// already called the student by name, and is updated.
    ///
    /// Without a third form, the place stays visible as "[seinen/ihren]" for
    /// students without a pronoun.
    pub fn render(&self, first_name: &str, form: FormOfAddress, named: &mut bool) -> String {
        let mut text = String::new();
        for part in &self.0 {
            match part {
                Part::Text(plain) => text.push_str(plain),
                Part::Name => {
                    let pronoun = match (form, at_sentence_start(&text)) {
                        (FormOfAddress::He, true) => "Er",
                        (FormOfAddress::He, false) => "er",
                        (FormOfAddress::She, true) => "Sie",
                        (FormOfAddress::She, false) => "sie",
                        (FormOfAddress::NameOnly, _) => first_name,
                    };
                    text.push_str(if *named { pronoun } else { first_name });
                    *named = true;
                }
                Part::Forms { he, she, name_only } => match (form, name_only) {
                    (FormOfAddress::He, _) => text.push_str(he),
                    (FormOfAddress::She, _) => text.push_str(she),
                    (FormOfAddress::NameOnly, Some(form)) => text.push_str(form),
                    (FormOfAddress::NameOnly, None) => {
                        text.push_str(&format!("[{he}/{she}]"));
                    }
                },
            }
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FORMS: [FormOfAddress; 3] = [
        FormOfAddress::He,
        FormOfAddress::She,
        FormOfAddress::NameOnly,
    ];

    /// The text for "er", "sie" and the first name only.
    fn render(text: &str, named: bool) -> [String; 3] {
        let template = parse(text).unwrap();
        FORMS.map(|form| {
            let mut named = named;
            template.render("Kim", form, &mut named)
        })
    }

    #[test]
    fn name_comes_first_and_the_pronoun_afterwards() {
        let text = "{Name} sägt genau.";
        assert_eq!(render(text, false), ["Kim sägt genau."; 3]);
        assert_eq!(
            render(text, true),
            ["Er sägt genau.", "Sie sägt genau.", "Kim sägt genau."]
        );
        assert_eq!(
            render("Beim Sägen hilft {Name} gern. {Name} ist geduldig.", true),
            [
                "Beim Sägen hilft er gern. Er ist geduldig.",
                "Beim Sägen hilft sie gern. Sie ist geduldig.",
                "Beim Sägen hilft Kim gern. Kim ist geduldig."
            ]
        );
    }

    #[test]
    fn the_name_appears_once_in_a_text() {
        let mut named = false;
        let template = parse("{Name} plant, und {Name} baut.").unwrap();
        let text = template.render("Kim", FormOfAddress::She, &mut named);
        assert_eq!(text, "Kim plant, und sie baut.");
        assert!(named);
    }

    #[test]
    fn forms_follow_the_form_of_address() {
        assert_eq!(
            render("hält {seinen/ihren} Platz sauber", false),
            [
                "hält seinen Platz sauber",
                "hält ihren Platz sauber",
                "hält [seinen/ihren] Platz sauber"
            ]
        );
        assert_eq!(
            render("hält { seinen / ihren / den } Platz sauber", false)[2],
            "hält den Platz sauber"
        );
        assert_eq!(render("Schüler{/in}", false)[..2], ["Schüler", "Schülerin"]);
    }

    #[test]
    fn faulty_placeholders_are_explained() {
        for (text, part) in [
            ("{Vorname} sägt", "„{Vorname}“ kennt florg nicht"),
            ("{a/b/c/d}", "kennt florg nicht"),
            ("{}", "kennt florg nicht"),
            ("{/}", "fehlen die Formen"),
            ("{Name sägt", "fehlt die schließende"),
            ("{Name {er/sie}", "fehlt die schließende"),
            ("Name} sägt", "fehlt die öffnende"),
        ] {
            let error = parse(text).unwrap_err();
            assert!(error.contains(part), "{text}: {error}");
        }
    }
}
