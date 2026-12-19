//! Finding save folders beyond the save database: Steam Cloud's own file list, and
//! guesses (by name, by what changed while a game ran) that the user confirms.

pub mod steam_cloud;
pub mod guess;
pub mod suggestions;
