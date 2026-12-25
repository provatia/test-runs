//! The videos of a text, and what a request states of each.

use std::collections::HashSet;

use provatia_api::{Members, member};
use provatia_qti::Language;
use serde_json::Value;

use super::path;
use crate::api::problem::ApiError;
use crate::content::questions::documents::texts::Text;
use crate::content::questions::documents::videos::{Captions, Video};

/// What `members` state of the videos of `texts`, unless one of these is at
/// fault.
pub(super) fn read(members: &mut Members<ApiError>, texts: Option<&[&Text]>) -> Vec<Video> {
    let mut files: Vec<&str> = Vec::new();
    for file in texts.into_iter().flatten().flat_map(|text| text.videos()) {
        match file {
            None => members.fault(
                "text",
                "must name the file of each video in its src, and hold nothing in the video",
            ),
            Some(file) if files.contains(&file) => {
                members.fault("text", &format!("must hold the video {file} once"));
            }
            Some(file) => files.push(file),
        }
    }
    let mut described = HashSet::new();
    let mut is_known = |value: &Value| {
        let file = member::string(value)?;
        // A text at fault is named itself, and may hold the video.
        if texts.is_some() && !files.contains(&file.as_str()) {
            return Err("must be the src of a video of the text".to_owned());
        }
        if !described.insert(file.clone()) {
            return Err("must not be that of another entry".to_owned());
        }
        Ok(file)
    };
    let videos = members.optional_each("videos", .., |entry| {
        let file = entry.required("file", &mut is_known);
        let mut has_captions = false;
        let captions = entry.optional_object("captions", |captions| {
            has_captions = true;
            let file = captions.required("file", path);
            let language = captions.required("language", member::parsed::<Language>);
            Some(Captions {
                file: file?,
                language: language?,
            })
        });
        let says_nothing = entry
            .optional("says_nothing", member::boolean)
            .unwrap_or_default();
        if has_captions && says_nothing {
            entry.fault("says_nothing", "must not be true beside captions");
        } else if !has_captions && !says_nothing {
            entry.fault("captions", "is required, unless says_nothing is true");
        }
        Some(Video {
            file: file?,
            captions,
            says_nothing,
        })
    });
    for file in files {
        if !described.contains(file) {
            members.fault(
                "videos",
                &format!("must state the captions of {file}, or that it says nothing"),
            );
        }
    }
    videos.unwrap_or_default()
}
