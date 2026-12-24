//! Native catalog filters. Only send fields supported by the selected provider.
use crate::customize::Section::FilterValues;
use crate::model::{get, strv, Action::*, Data, Panel::Options, Row, Tile};

const TV: &[(&str, &str)] = &[("genre", "Genre"), ("year", "Year"), ("sort", "Sort")];
const ANIME: &[(&str, &str)] = &[
    ("genre", "Genre"),
    ("format", "Format"),
    ("season", "Season"),
    ("year", "Year"),
    ("audio", "Audio"),
    ("status", "Status"),
];

/// The genres the site of the Anime page knows.
pub const ANIME_GENRES: &[&str] = &[
    "Action", "Adventure", "Comedy", "Drama", "Ecchi", "Fantasy", "Horror", "Mahou Shoujo", "Mecha", "Music", "Mystery", "Psychological", "Romance", "Sci-Fi",
    "Slice of Life", "Sports", "Supernatural", "Thriller",
];
pub fn panel(data: &Data, field: Option<&'static str>) -> Row {
    let browse = get(data, "browse");
    let anime = browse["section"] == "Discover"
        || (browse["section"] == "Search" && browse["catalog"] == "anime");
    let fields = if anime {
        ANIME
    } else if browse["section"] == "Search" {
        &[
            ("genre", "Genre"),
            ("year", "Year"),
            ("format", "Format"),
            ("sort", "Sort"),
        ]
    } else {
        TV
    };
    let draft = get(data, "filter-draft");
    let Some(key) = field else {
        let mut items: Vec<_> = fields
            .iter()
            .map(|&(id, label)| {
                let value = strv(&draft[id]);
                Tile::new(label, Show(Options(FilterValues(id)))).note(if value.is_empty() {
                    "Any"
                } else {
                    value
                })
            })
            .collect();
        items.push(Tile::new("Show results", ApplyFilters(false)));
        items.push(Tile::new("Reset", ApplyFilters(true)));
        return Row::new("Filters", items);
    };
    let title = fields
        .iter()
        .find(|(id, _)| *id == key)
        .map_or("Filters", |f| f.1);
    let mut items = Vec::new();
    let mut selected = 0;
    let mut option = |v: &str| {
        let mut t = Tile::new(
            if v.is_empty() { "Any" } else { v },
            SetFilter(key, v.into()),
        );
        if strv(&draft[key]) == v {
            selected = items.len();
            t.note = "✓".into();
        }
        items.push(t);
    };
    option("");
    let values: &[&str] = match key {
        "genre" if anime => ANIME_GENRES,
        "genre" => &[
            "Action",
            "Adventure",
            "Animation",
            "Comedy",
            "Crime",
            "Documentary",
            "Drama",
            "Family",
            "Fantasy",
            "Horror",
            "Mystery",
            "Romance",
            "Science Fiction",
            "Thriller",
            "Western",
            "Action & Adventure",
            "Sci-Fi & Fantasy",
            "Reality",
        ],
        "format" if !anime => &["Series", "Movie"],
        "format" => &["TV", "MOVIE", "OVA", "ONA", "SPECIAL"],
        "season" => &["WINTER", "SPRING", "SUMMER", "FALL"],
        "audio" => &["dub", "sub"],
        "status" => &["RELEASING", "FINISHED", "NOT_YET_RELEASED"],
        "sort" => &["Top rated", "Most votes", "Newest"],
        "year" => {
            let mut time: libc::tm = unsafe { std::mem::zeroed() };
            let now = unsafe { libc::time(std::ptr::null_mut()) };
            if !unsafe { libc::localtime_r(&now, &mut time) }.is_null() {
                let top = time.tm_year + 1900 + i32::from(anime);
                for i in 0..if anime { 65 } else { 90 } {
                    option(&(top - i).to_string())
                }
            }
            &[]
        }
        _ => &[],
    };
    for value in values {
        option(value)
    }
    let mut row = Row::new(title, items);
    row.at = selected;
    row
}
