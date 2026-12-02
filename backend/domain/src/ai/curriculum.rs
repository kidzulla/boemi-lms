//! Curriculum subjects offered in the generate form (PRD AI 6.4): application
//! data shipped with a release, separate from the school's own subject master
//! data. Extending to another level means adding data here, never a new
//! prompt template (ADR-23).

/// One curriculum subject and the short names a school may use for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurriculumSubject {
    /// Name shown in the form and sent to the provider.
    pub name: &'static str,
    /// Other exact spellings that mean the same subject.
    pub aliases: &'static [&'static str],
}

const fn subject(name: &'static str, aliases: &'static [&'static str]) -> CurriculumSubject {
    CurriculumSubject { name, aliases }
}

/// SMP kelas 7–9 (Permendikbudristek 12/2024 jo. Permendikdasmen 13/2025).
pub const SMP_SUBJECTS: [CurriculumSubject; 20] = [
    subject("Pendidikan Agama Islam dan Budi Pekerti", &[]),
    subject("Pendidikan Agama Kristen dan Budi Pekerti", &[]),
    subject("Pendidikan Agama Katolik dan Budi Pekerti", &[]),
    subject("Pendidikan Agama Hindu dan Budi Pekerti", &[]),
    subject("Pendidikan Agama Buddha dan Budi Pekerti", &[]),
    subject("Pendidikan Agama Khonghucu dan Budi Pekerti", &[]),
    subject("Pendidikan Pancasila", &[]),
    subject("Bahasa Indonesia", &[]),
    subject("Matematika", &[]),
    subject(
        "Ilmu Pengetahuan Alam (IPA)",
        &["Ilmu Pengetahuan Alam", "IPA"],
    ),
    subject(
        "Ilmu Pengetahuan Sosial (IPS)",
        &["Ilmu Pengetahuan Sosial", "IPS"],
    ),
    subject("Bahasa Inggris", &[]),
    subject(
        "Pendidikan Jasmani, Olahraga, dan Kesehatan (PJOK)",
        &["Pendidikan Jasmani, Olahraga, dan Kesehatan", "PJOK"],
    ),
    subject("Informatika", &[]),
    subject("Seni Musik", &[]),
    subject("Seni Rupa", &[]),
    subject("Seni Teater", &[]),
    subject("Seni Tari", &[]),
    subject("Prakarya", &[]),
    subject(
        "Koding dan Kecerdasan Artifisial (KKA)",
        &["Koding dan Kecerdasan Artifisial", "KKA"],
    ),
];

/// Grades the generate form accepts in v1.3.0 (SMP).
pub const SMP_GRADES: [i16; 3] = [7, 8, 9];

/// Subject names for the form, in curriculum order.
pub fn subject_names() -> Vec<String> {
    SMP_SUBJECTS.iter().map(|s| s.name.to_owned()).collect()
}

fn same(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// `true` when `name` is exactly one of the curriculum names.
pub fn is_curriculum_subject(name: &str) -> bool {
    SMP_SUBJECTS.iter().any(|s| s.name == name)
}

/// The curriculum subject a room's subject name stands for, only on an exact
/// match (ignoring case and surrounding spaces) with the name or one of its
/// listed spellings (FR-89: "terisi otomatis hanya bila cocok persis").
pub fn suggested_subject(room_subject_name: &str) -> Option<&'static str> {
    SMP_SUBJECTS
        .iter()
        .find(|s| {
            same(s.name, room_subject_name) || s.aliases.iter().any(|a| same(a, room_subject_name))
        })
        .map(|s| s.name)
}

/// Grade a class name clearly starts with: `7A`, `8-B`, `Kelas 9 C`, `VII A`,
/// `VIII-2`, `IX`. Anything else is unclear.
fn grade_of_class(name: &str) -> Option<i16> {
    let upper = name.trim().to_uppercase();
    let rest = upper
        .strip_prefix("KELAS")
        .map_or(upper.as_str(), str::trim);
    let token: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect();
    let digits: String = token.chars().take_while(char::is_ascii_digit).collect();
    if !digits.is_empty() {
        return digits
            .parse::<i16>()
            .ok()
            .filter(|g| SMP_GRADES.contains(g));
    }
    // Only when the letters end with the numeral: "VIIA" is unclear,
    // "VII A" and "VII-A" are grade 7.
    match token.as_str() {
        "VII" => Some(7),
        "VIII" => Some(8),
        "IX" => Some(9),
        _ => None,
    }
}

/// The grade to pre-fill, only when every target class of the room is
/// clearly the same grade (PRD AI 5.1).
pub fn suggested_grade<S: AsRef<str>>(class_names: &[S]) -> Option<i16> {
    let mut grades = class_names.iter().map(|name| grade_of_class(name.as_ref()));
    let first = grades.next()??;
    grades.all(|g| g == Some(first)).then_some(first)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_has_the_twenty_subjects_of_the_prd() {
        let names = subject_names();
        assert_eq!(names.len(), 20);
        assert!(names.contains(&"Matematika".to_owned()));
        assert!(names.contains(&"Koding dan Kecerdasan Artifisial (KKA)".to_owned()));
        let mut unique = names.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), names.len());
    }

    #[test]
    fn subject_is_suggested_only_on_an_exact_match() {
        assert_eq!(suggested_subject("Matematika"), Some("Matematika"));
        assert_eq!(suggested_subject("  matematika "), Some("Matematika"));
        assert_eq!(
            suggested_subject("IPA"),
            Some("Ilmu Pengetahuan Alam (IPA)")
        );
        assert_eq!(
            suggested_subject("Ilmu Pengetahuan Sosial"),
            Some("Ilmu Pengetahuan Sosial (IPS)")
        );
        assert_eq!(suggested_subject("Matematika Wajib"), None);
        assert_eq!(suggested_subject("Fisika"), None);
        assert_eq!(suggested_subject(""), None);
    }

    #[test]
    fn only_listed_names_are_curriculum_subjects() {
        assert!(is_curriculum_subject("Bahasa Indonesia"));
        assert!(!is_curriculum_subject("IPA"));
        assert!(!is_curriculum_subject("bahasa indonesia"));
    }

    #[test]
    fn grade_is_read_from_clear_class_names() {
        for (name, grade) in [
            ("7A", Some(7)),
            ("8-B", Some(8)),
            ("9", Some(9)),
            ("Kelas 7 C", Some(7)),
            ("kelas 9a", Some(9)),
            ("VII A", Some(7)),
            ("VIII-2", Some(8)),
            ("IX", Some(9)),
            ("Kelas VIII B", Some(8)),
            ("VIIA", None),
            ("10A", None),
            ("X IPA 1", None),
            ("Unggulan", None),
            ("", None),
        ] {
            assert_eq!(grade_of_class(name), grade, "{name}");
        }
    }

    #[test]
    fn grade_is_suggested_only_when_all_classes_agree() {
        assert_eq!(suggested_grade(&["7A", "7B", "VII C"]), Some(7));
        assert_eq!(suggested_grade(&["7A", "8A"]), None);
        assert_eq!(suggested_grade(&["7A", "Unggulan"]), None);
        assert_eq!(suggested_grade::<&str>(&[]), None);
    }
}
