//! The level a stamp is made at.

use crate::confidentiality;
use crate::starter;
use crate::yamlfile;
use std::path::Path;

/// The level of the repository, as `--parts` of the planner gives it: by the organisation's file where it is
/// there; else the line `confidentiality:` of `watchbill.yml`, which the organisation's list cannot be held to.
/// The error says why it is not known.
fn level_of(root: &str, settings: &yamlfile::Document, organisation: &Path) -> Result<String, String> {
    if organisation.exists() {
        let found = confidentiality::read(organisation)?;
        return confidentiality::repository_level(Path::new(root), &found);
    }
    let place = [yamlfile::Part::from("confidentiality")];
    if settings.has(&place) {
        return settings.text(&place).map_err(|why| why.to_string());
    }
    Err(format!(
        "there is no organisation's file {}, and watchbill.yml has no line confidentiality:, so the level is the most restrictive of a list that is not there",
        organisation.display()
    ))
}

/// `wb answer <plan> [--show | [--suggested] [<question> <answer>]...]` and `wb answer --change <n> […]` (#145).
/// The level the stamp holds for a session in a view (#209), and why where it is not the level the repository
/// gives. Where the organisation's file can be read, the rule decides: a `watchbill.yml` that gives no level
/// that holds (a level not on the list, or `levels` or `runners`) is the organisation's most restrictive level,
/// and the reason is returned to be said. Where the organisation's file is not there, the line `confidentiality:`
/// of `watchbill.yml` is the level; with none there is no list to take the most restrictive of, so the level is
/// `not known`, which says nothing on standard error. A file of the organisation that cannot be read is `not known`
/// too, with its reason.
pub(crate) fn stamp_level(root: &str, organisation: &Path) -> (String, Option<String>) {
    let not_known = "not known".to_string();
    let settings = match starter::settings(root) {
        Ok(settings) => settings,
        Err(why) => return (not_known, Some(why)),
    };
    if !organisation.exists() {
        return match level_of(root, &settings, organisation) {
            Ok(level) => (level, None),
            Err(_) => (not_known, None),
        };
    }
    match confidentiality::read(organisation) {
        Err(why) => (not_known, Some(why)),
        Ok(found) => match confidentiality::repository_level(Path::new(root), &found) {
            Ok(level) => (level, None),
            Err(why) => (found.strictest().to_string(), Some(why)),
        },
    }
}
