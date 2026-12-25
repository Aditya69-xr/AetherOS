#![no_std]
#![forbid(unsafe_code)]
use core::fmt;

pub struct Screen<'a> {
    buf: &'a mut [u8],
    width: usize,
    height: usize,
    pitch: usize,
    step: usize,
    bgr: bool,
    cursor: (usize, usize),
}
impl<'a> Screen<'a> {
    pub fn new(buf: &'a mut [u8], width: usize, height: usize, stride: usize,
               step: usize, bgr: bool) -> Option<Self> {
        let pitch = stride.checked_mul(step)?;
        if width == 0 || height == 0 || stride < width || !(3..=4).contains(&step)
            || pitch.checked_mul(height)? > buf.len() { return None; }
        Some(Self {buf,width,height,pitch,step,bgr,cursor:(24,44)})
    }
    pub fn pixel(&mut self, x:usize, y:usize, mut color:[u8;3]) {
        if x >= self.width || y >= self.height { return; }
        let off = y*self.pitch + x*self.step;
        if self.bgr {color.reverse();}
        self.buf[off..off+3].copy_from_slice(&color);
    }
    pub fn clear(&mut self) {
        for y in 0..self.height {
            for x in 0..self.width {
                let rgb = match (y,x) {
                    (23..=27,24..=92) => [141,228,202],
                    (23..=27,93..=161) => [124,164,246],
                    _ => [12,23,30],
                };
                self.pixel(x,y,rgb);
            }
        }
    }
}
// Original 5 by 7 uppercase glyphs. Each byte describes one row.
fn glyph(c:u8)->[u8;7] {
    match c {
        b'A'=>[14,17,17,31,17,17,17], b'E'=>[31,16,16,30,16,16,31],
        b'T'=>[31,4,4,4,4,4,4], b'H'=>[17,17,17,31,17,17,17],
        b'R'=>[30,17,17,30,20,18,17], b'O'=>[14,17,17,17,17,17,14],
        b'S'=>[15,16,16,14,1,1,30], b'D'=>[30,17,17,17,17,17,30],
        b'Y'=>[17,17,10,4,4,4,4], b'X'=>[17,17,10,4,10,17,17],
        b'V'=>[17,17,17,17,17,10,4], b'.'=>[0,0,0,0,0,0,4],
        b'0'=>[14,17,19,21,25,17,14], b'1'=>[4,12,4,4,4,4,14],
        b'2'=>[14,17,1,2,4,8,31], b'3'=>[30,1,1,14,1,1,30],
        b'4'=>[2,6,10,18,31,2,2], b'5'=>[31,16,16,30,1,1,30],
        b'6'=>[14,16,16,30,17,17,14], b'7'=>[31,1,2,4,8,8,8],
        b'8'=>[14,17,17,14,17,17,14], b'9'=>[14,17,17,15,1,1,14],
        _=>[0;7],
    }
}
impl fmt::Write for Screen<'_> {
    fn write_str(&mut self, s:&str)->fmt::Result {
        for b in s.bytes() {
            if b == 10 { self.cursor=(24,self.cursor.1+32);continue; }
            for (row,bits) in glyph(b).iter().enumerate() {
                for x in 0..15 {
                    if bits & (16 >> (x/3)) != 0 {
                        for y in 0..3 {self.pixel(self.cursor.0+x,self.cursor.1+3*row+y,[237,248,255]);}
                    }
                }
            }
            self.cursor.0+=18;
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn padded_bgr_and_clip(){
        let mut data=[0;24];
        let mut f=Screen::new(&mut data,2,2,3,4,true).unwrap();
        f.pixel(1,1,[1,2,3]);f.pixel(2,1,[4,5,6]);f.pixel(0,2,[1;3]);
        assert_eq!(&data[16..], &[3,2,1,0,0,0,0,0]);
    }
    #[test] fn rgb(){
        let mut data=[0;3];
        Screen::new(&mut data,1,1,1,3,false).unwrap().pixel(0,0,[1,2,3]);
        assert_eq!(data,[1,2,3]);
    }
    #[test] fn invalid(){
        let mut d=[0;8];
        assert!(Screen::new(&mut d,3,1,3,3,false).is_none());
        assert!(Screen::new(&mut d,1,2,usize::MAX,4,false).is_none());
        assert!(Screen::new(&mut d,2,1,1,3,false).is_none());
        assert!(Screen::new(&mut d,1,1,1,2,false).is_none());
    }
}
