fn main() {
    let relative = iri_rs::RelativeIri::parse("a").unwrap();
    let _ = relative.scheme();
}
