// The same three bars are used by the title bar and by Explorer at each DPI.
pub fn pixels(side: u32) -> Vec<u8> {
    let mut rgba = vec![0; (side * side * 4) as usize];
    let scale = |n: u32| (n * side + 16) / 32;
    for (x, top) in [(1, 17), (12, 10), (23, 3)] {
        let (left, right) = (scale(x), scale(x + 8));
        let (top, bottom) = (scale(top), scale(30));
        for y in top..bottom {
            for x in left..right {
                let corner = (x - left).min(right - 1 - x) + (y - top).min(bottom - 1 - y);
                if corner < side / 32 {
                    continue;
                }
                let offset = ((y * side + x) * 4) as usize;
                rgba[offset..offset + 4].copy_from_slice(&[116, 236, 190, 255]);
            }
        }
    }
    rgba
}
