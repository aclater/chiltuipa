#[test]
fn planted_fault_in_a_dependent_crate() {
    panic!("planted fault: must be caught although only chilpa-media changed");
}
