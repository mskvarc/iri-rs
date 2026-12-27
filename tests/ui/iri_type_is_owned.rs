fn f(_: &iri_rs::Iri) {}

fn main() {
    let borrowed = iri_rs::Iri::parse("http://a").unwrap();
    f(&borrowed);
}
