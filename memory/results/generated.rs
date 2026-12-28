#![forbid(unsafe_code)]
#![allow(unused_parens, non_snake_case, non_camel_case_types)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Slot_fe3fca15327a00e5 {
    pub v_value: u32,
    pub v_next: usize,
    pub v_parent: usize,
}
/// C function observe, lines 5–8.
/// * live non-null objects, handles preserve equality, all links and accessed offsets in bounds, no slot reuse or observable raw addresses
/// * private API, one initialized caller-owned region, no external access during operation
pub fn api_observe(region: &mut [Slot_fe3fca15327a00e5], v_a: usize, v_b: usize, v_v: u32) -> u32 {
    region[region[v_a].v_next].v_value = v_v;
    region[region[v_b].v_parent].v_value
}
/// C function windows, lines 12–16.
/// * live non-null objects, handles preserve equality, all links and accessed offsets in bounds, no slot reuse or observable raw addresses
/// * private API, one initialized caller-owned region, no external access during operation
pub fn api_windows(region: &mut [u32], v_p: usize, v_q: usize, v_x: u32) -> u32 {
    region[v_p + 1] = v_x;
    region[v_q + 1] = region[v_p];
    region[v_q]
}
/// C function ring, lines 17–21.
/// * live non-null objects, handles preserve equality, all links and accessed offsets in bounds, no slot reuse or observable raw addresses
/// * private API, one initialized caller-owned region, no external access during operation
pub fn api_ring(region: &mut [Slot_fe3fca15327a00e5], v_x: usize, v_y: usize) -> u32 {
    region[v_x].v_next = v_y;
    region[v_y].v_next = v_x;
    region[region[region[v_x].v_next].v_next].v_value
}
/// C function identify, lines 22–24.
/// * live non-null objects, handles preserve equality, all links and accessed offsets in bounds, no slot reuse or observable raw addresses
/// * private API, one initialized caller-owned region, no external access during operation
pub fn api_identify(region: &[Slot_fe3fca15327a00e5], v_a: usize, v_b: usize) -> u32 {
    u32::from(region[v_a].v_next == v_b)
}
/// C function touch, lines 2–7.
/// * live non-null objects, handles preserve equality, all links and accessed offsets in bounds, no slot reuse or observable raw addresses
/// * private API, one initialized caller-owned region, no external access during operation
pub fn api_touch(region: &mut [Slot_fe3fca15327a00e5], v_a: usize, v_b: usize, v_x: u32) -> u32 {
    region[v_a].v_next = v_b;
    region[v_b].v_parent = v_a;
    region[v_a].v_value = v_x;
    region[v_b].v_value
}
/// C function update, lines 8–11.
/// * live non-null objects, handles preserve equality, all links and accessed offsets in bounds, no slot reuse or observable raw addresses
/// * private API, one initialized caller-owned region, no external access during operation
pub fn api_update(region: &mut [u32], v_dst: usize, v_src: usize, v_value: u32) -> u32 {
    region[v_dst] = v_value;
    region[v_src]
}
/// C function relink, lines 2–4.
/// * live non-null objects, handles preserve equality, all links and accessed offsets in bounds, no slot reuse or observable raw addresses
/// * private API, one initialized caller-owned region, no external access during operation
pub fn api_relink(
    region: &mut [Slot_fe3fca15327a00e5],
    v_root: usize,
    v_node: usize,
    v_tag: u32,
) -> u32 {
    let arg0 = region[v_root].v_parent;
    let arg1 = v_node;
    let arg2 = v_tag;
    api_touch(region, arg0, arg1, arg2)
}
/// C function pass, lines 9–11.
/// * live non-null objects, handles preserve equality, all links and accessed offsets in bounds, no slot reuse or observable raw addresses
/// * private API, one initialized caller-owned region, no external access during operation
pub fn api_pass(region: &mut [u32], v_left: usize, v_right: usize, v_x: u32) -> u32 {
    let arg0 = v_left;
    let arg1 = v_right;
    let arg2 = v_x;
    api_update(region, arg0, arg1, arg2)
}
