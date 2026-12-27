fn main() {
    let mut iri = iri_rs::Iri::parse(String::from("http://a")).unwrap();
    iri.set_scheme(None);
}
