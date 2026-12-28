//! [`Level`], which of the `x86_64` kernels the CPU runs.

#[cfg(feature = "std")]
use core::sync::atomic::{AtomicU8, Ordering};

/// The level that the CPU was found to have, as a number, or 0 before the first question.
#[cfg(feature = "std")]
static FOUND: AtomicU8 = AtomicU8::new(0);

/// The instruction sets of the `x86_64` kernels, from the least.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Level {
    /// SSE2, which every `x86_64` CPU has.
    Sse2 = 1,
    /// SSSE3, for `pshufb`.
    Ssse3 = 2,
    /// AVX2, BMI1, BMI2, LZCNT and POPCNT, the integer part of x86-64-v3. Every CPU with AVX2 has the others too.
    Avx2 = 3,
}

impl Level {
    /// The level that the target features enabled at compile time guarantee.
    pub(crate) const STATIC: Level = if cfg!(all(
        target_feature = "avx2",
        target_feature = "bmi1",
        target_feature = "bmi2",
        target_feature = "lzcnt",
        target_feature = "popcnt"
    )) {
        Level::Avx2
    } else if cfg!(target_feature = "ssse3") {
        Level::Ssse3
    } else {
        Level::Sse2
    };

    /// Asks the CPU for its level, which is no lower than the static one.
    #[cfg(any(feature = "std", test, iri_rs_fuzzing))]
    #[cold]
    pub(crate) fn detect() -> Level {
        let (ssse3, avx2) = (
            std::is_x86_feature_detected!("ssse3"),
            std::is_x86_feature_detected!("avx2")
                && std::is_x86_feature_detected!("bmi1")
                && std::is_x86_feature_detected!("bmi2")
                && std::is_x86_feature_detected!("lzcnt")
                && std::is_x86_feature_detected!("popcnt"),
        );
        let level = if avx2 {
            Level::Avx2
        } else if ssse3 {
            Level::Ssse3
        } else {
            Level::Sse2
        };
        level.max(Level::STATIC)
    }

    /// The level of the CPU: detected on the first call and kept in one byte, or the static level where that is the
    /// highest.
    #[cfg(feature = "std")]
    #[inline]
    pub(crate) fn current() -> Level {
        /// Detects the level and keeps it.
        #[cold]
        #[inline(never)]
        fn first() -> Level {
            let level = Level::detect();
            FOUND.store(level as u8, Ordering::Relaxed);
            level
        }

        if Level::STATIC == Level::Avx2 {
            return Level::Avx2;
        }
        match FOUND.load(Ordering::Relaxed) {
            3 => Level::Avx2,
            2 => Level::Ssse3,
            1 => Level::Sse2,
            _ => first(),
        }
    }

    /// Whether [`current`](Level::current) is known to be the highest level. On such a CPU too it is not before the
    /// first call of `current`.
    #[cfg(feature = "std")]
    #[inline]
    pub(crate) fn is_known_highest() -> bool {
        Level::STATIC == Level::Avx2 || FOUND.load(Ordering::Relaxed) == Level::Avx2 as u8
    }

    /// The level of the CPU, known only at compile time without `std`.
    #[cfg(not(feature = "std"))]
    #[inline]
    pub(crate) const fn current() -> Level {
        Level::STATIC
    }

    /// Whether [`current`](Level::current) is the highest level, known only at compile time without `std`.
    #[cfg(not(feature = "std"))]
    #[inline]
    pub(crate) const fn is_known_highest() -> bool {
        matches!(Level::STATIC, Level::Avx2)
    }
}
