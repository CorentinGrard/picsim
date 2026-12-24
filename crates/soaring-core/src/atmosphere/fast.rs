//! Runs the heavy loops with the widest instructions the processor has.

/// Declares a function twice, for processors with AVX2 and FMA (all since about 2013) and for any
/// other, and picks one when called. The body must be `#[inline(always)]` to be compiled twice.
macro_rules! fast {
    ($vis:vis fn $name:ident($($arg:ident: $type:ty),* $(,)?) $(-> $out:ty)? = $body:expr;) => {
        #[allow(clippy::too_many_arguments)]
        $vis fn $name($($arg: $type),*) $(-> $out)? {
            #[cfg(target_arch = "x86_64")]
            {
                #[target_feature(enable = "avx2,fma")]
                #[allow(clippy::too_many_arguments)]
                fn wide($($arg: $type),*) $(-> $out)? {
                    $body
                }
                if is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma") {
                    // SAFETY: the processor has these instructions.
                    return unsafe { wide($($arg),*) };
                }
            }
            $body
        }
    };
}
pub(super) use fast;

/// Lets threads write different columns of one array at the same time.
#[derive(Clone, Copy)]
pub(super) struct Columns(*mut f32, usize);

// SAFETY: every use writes a column from one thread only, and never reads one that another writes.
unsafe impl Send for Columns {}
unsafe impl Sync for Columns {}

impl Columns {
    pub fn new(of: &mut [f32], nz: usize) -> Self {
        Self(of.as_mut_ptr(), nz)
    }

    #[inline(always)]
    pub unsafe fn read<'a>(self, c: usize) -> &'a [f32] {
        unsafe { std::slice::from_raw_parts(self.0.add(c * self.1), self.1) }
    }

    #[inline(always)]
    pub unsafe fn write<'a>(self, c: usize) -> &'a mut [f32] {
        unsafe { std::slice::from_raw_parts_mut(self.0.add(c * self.1), self.1) }
    }
}
