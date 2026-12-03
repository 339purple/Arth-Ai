use std::sync::Once;

pub fn register() {
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        // The published binding erases the SQLite extension ABI. This entry
        // point is statically linked, never supplied by user input.
        unsafe {
            rusqlite::ffi::sqlite3_auto_extension(Some(std::mem::transmute::<
                unsafe extern "C" fn(),
                unsafe extern "C" fn(
                    *mut rusqlite::ffi::sqlite3,
                    *mut *mut std::ffi::c_char,
                    *const rusqlite::ffi::sqlite3_api_routines,
                ) -> std::ffi::c_int,
            >(sqlite_vec::sqlite3_vec_init)));
        }
    });
}
