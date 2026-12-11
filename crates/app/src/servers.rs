use mapache_io::osm_auth::Server;

use crate::i18n::tr;

pub fn icon(s: &Server) -> &'static str {
    if s.is_live() {
        "globe"
    } else if s.is_real() {
        "map"
    } else {
        "flask-conical"
    }
}

pub fn of_mode(configured: &Server) -> Vec<Server> {
    Server::known().into_iter().filter(|s| mapache_io::osm_auth::same_world(&s.web, &configured.web)).collect()
}

pub fn label(s: &Server) -> String {
    if s.is_live() {
        "OpenStreetMap".into()
    } else if *s == Server::dev() {
        tr("Development server").to_string()
    } else {
        tr(&s.name).to_string()
    }
}
