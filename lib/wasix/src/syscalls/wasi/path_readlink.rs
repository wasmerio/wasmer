use super::*;
use crate::syscalls::*;

/// ### `path_readlink()`
/// Read the value of a symlink
/// Inputs:
/// - `Fd dir_fd`
///     The base directory from which `path` is understood
/// - `const char *path`
///     Pointer to UTF-8 bytes that make up the path to the symlink
/// - `u32 path_len`
///     The number of bytes to read from `path`
/// - `u32 buf_len`
///     Space available pointed to by `buf`
/// Outputs:
/// - `char *buf`
///     Pointer to characters containing the path that the symlink points to
/// - `u32 buf_used`
///     The number of bytes written to `buf`
#[instrument(level = "trace", skip_all, fields(%dir_fd, path = field::Empty), ret)]
pub fn path_readlink<M: MemorySize>(
    mut ctx: FunctionEnvMut<'_, WasiEnv>,
    dir_fd: WasiFd,
    path: WasmPtr<u8, M>,
    path_len: M::Offset,
    buf: WasmPtr<u8, M>,
    buf_len: M::Offset,
    buf_used: WasmPtr<M::Offset, M>,
) -> Result<Errno, WasiError> {
    WasiEnv::do_pending_operations(&mut ctx)?;

    let env = ctx.data();
    let (memory, mut state, inodes) = unsafe { env.get_memory_and_wasi_state_and_inodes(&ctx, 0) };

    let base_dir = wasi_try_ok!(state.fs.get_fd(dir_fd));
    let mut path_str = unsafe { get_input_str_ok!(&memory, path, path_len) };
    Span::current().record("path", path_str.as_str());

    let (inode, owner) = wasi_try_ok!(
        state
            .fs
            .get_owned_inode_at_path(inodes, dir_fd, &path_str, false)
    );
    wasi_try_ok!(
        state
            .fs
            .check_path_right(&base_dir, &owner, Rights::PATH_READLINK)
    );

    {
        let guard = inode.read();
        if let Kind::Symlink { relative_path, .. } = guard.deref() {
            let rel_path_str = relative_path.to_string_lossy();
            let target_bytes = rel_path_str.as_bytes();
            let copy_len = usize::try_from(buf_len.into())
                .map_or(target_bytes.len(), |len| target_bytes.len().min(len));
            let copy_len_offset = wasi_try_ok!(to_offset::<M>(copy_len));

            let out = wasi_try_mem_ok!(buf.slice(&memory, buf_len));
            let buf_used_out = wasi_try_mem_ok!(buf_used.slice(&memory, M::ONE));
            if copy_len > 0 {
                wasi_try_mem_ok!(
                    out.subslice(0..copy_len_offset.into())
                        .write_slice(&target_bytes[..copy_len])
                );
            }
            wasi_try_mem_ok!(buf_used_out.write(0, copy_len_offset));
        } else {
            return Ok(Errno::Inval);
        }
    }

    Ok(Errno::Success)
}
