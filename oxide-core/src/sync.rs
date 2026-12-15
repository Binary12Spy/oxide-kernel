use core::{
    alloc::GlobalAlloc,
    arch::asm,
    cell::UnsafeCell,
    marker::PhantomData,
    ops::{Deref, DerefMut},
    sync::atomic::{AtomicBool, Ordering},
};

use crate::bitmap_allocator::BitmapAllocator;

/// A spinlock that also disables supervisor interrupts while held.
///
/// Guards must be dropped in reverse (LIFO) order of acquisition: each guard
/// restores the interrupt state it saw when it was created, so releasing an
/// outer guard first would re-enable interrupts while an inner lock is held.
pub struct SpinLock<T> {
    locked: AtomicBool,
    resource: UnsafeCell<T>,
}

impl<T> SpinLock<T> {
    pub const fn new(resource: T) -> Self {
        Self {
            locked: AtomicBool::new(false),
            resource: UnsafeCell::<T>::new(resource),
        }
    }

    pub fn lock(&self) -> SpinLockGuard<'_, T> {
        let interrupt_before = get_interrupt_enable_then_disable();

        while self
            .locked
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            core::hint::spin_loop();
        }

        SpinLockGuard::new(self, interrupt_before)
    }

    pub fn try_lock(&self) -> Option<SpinLockGuard<'_, T>> {
        let interrupt_before = get_interrupt_enable_then_disable();

        match self
            .locked
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
        {
            Err(_) => {
                if interrupt_before {
                    set_interrupt_enable();
                };
                None
            }
            Ok(_) => Some(SpinLockGuard::new(self, interrupt_before)),
        }
    }
}

unsafe impl<T: Send> Sync for SpinLock<T> {}

pub struct SpinLockGuard<'a, T> {
    lock: &'a SpinLock<T>,
    interrupt_before: bool,
    _not_send: PhantomData<*mut ()>,
}

impl<'a, T> SpinLockGuard<'a, T> {
    const fn new(lock: &'a SpinLock<T>, interrupt_before: bool) -> Self {
        Self {
            lock,
            interrupt_before,
            _not_send: PhantomData,
        }
    }
}

impl<'a, T> Deref for SpinLockGuard<'a, T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        unsafe { &*self.lock.resource.get() }
    }
}

impl<'a, T> DerefMut for SpinLockGuard<'a, T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        unsafe { &mut *self.lock.resource.get() }
    }
}

impl<'a, T> Drop for SpinLockGuard<'a, T> {
    fn drop(&mut self) {
        self.lock.locked.store(false, Ordering::Release);
        if self.interrupt_before {
            set_interrupt_enable();
        }
    }
}

/// Boot-time self-test for `SpinLock`.
///
/// Independent of boot order: it sets the interrupt state it needs for each
/// case and restores the original state at the end.
pub fn self_test() {
    let original = interrupts_enabled();

    // Case 1: starts with interrupts ON. Data persists; SIE is off while
    // locked and restored on drop.
    set_interrupts(true);
    let lock = SpinLock::new(false);
    {
        let mut guard = lock.lock();
        assert!(!interrupts_enabled(), "sie enabled while locked");
        *guard = true;
    }
    assert!(interrupts_enabled(), "sie not restored after unlock");
    assert!(*lock.lock(), "mutation did not persist across guards");

    // Case 2: starts with interrupts OFF (like a trap handler). The guard
    // must not turn them on.
    set_interrupts(false);
    drop(lock.lock());
    assert!(
        !interrupts_enabled(),
        "unlock enabled interrupts that were off before locking"
    );

    // Case 3: nested locks released in LIFO order. SIE stays off until the
    // outer lock is released.
    set_interrupts(true);
    let lock_2 = SpinLock::new(0u32);
    let outer = lock.lock();
    let inner = lock_2.lock();
    drop(inner);
    assert!(
        !interrupts_enabled(),
        "inner unlock enabled interrupts while outer lock held"
    );
    drop(outer);
    assert!(interrupts_enabled(), "outer unlock did not restore sie");

    // Case 4: try_lock fails on a held lock and leaves the interrupt state
    // exactly as it found it. Interrupts are turned on by hand while the lock
    // is held so a failed try_lock has something to restore.
    let guard = lock.lock();
    set_interrupts(true);
    assert!(lock.try_lock().is_none(), "try_lock succeeded on held lock");
    assert!(
        interrupts_enabled(),
        "failed try_lock left interrupts disabled"
    );
    set_interrupts(false);
    drop(guard);

    // Case 5: try_lock succeeds on a free lock and behaves like lock().
    set_interrupts(true);
    {
        let guard = lock.try_lock().expect("try_lock failed on free lock");
        assert!(*guard, "try_lock guard sees wrong data");
        assert!(!interrupts_enabled(), "sie enabled while try_lock held");
    }
    assert!(interrupts_enabled(), "try_lock unlock did not restore sie");

    // The lock is usable again after all of the above.
    assert!(lock.try_lock().is_some(), "lock stuck after tests");

    set_interrupts(original);
    crate::println!("self-test:spinlock:ok");
}

fn interrupts_enabled() -> bool {
    let sstatus: usize;
    unsafe {
        asm!(
            "csrr {sstatus}, sstatus",
            sstatus = out(reg) sstatus,
            options(nostack)
        );
    }
    sstatus & 0b10 != 0
}

fn set_interrupts(enabled: bool) {
    unsafe {
        if enabled {
            asm!("csrsi sstatus, 2", options(nostack));
        } else {
            asm!("csrci sstatus, 2", options(nostack));
        }
    }
}

fn get_interrupt_enable_then_disable() -> bool {
    let sie_before: usize;

    unsafe {
        asm!(
            "csrrci {sie_before}, sstatus, 2",
            sie_before = out(reg) sie_before,
            options(nostack)
        );
    }

    sie_before & 0b10 == 0b10
}

fn set_interrupt_enable() {
    unsafe {
        asm!("csrsi sstatus, 2", options(nostack));
    }
}
