//! Contain recoverable allocation and validation errors on the render thread.
pub(in crate::ui) fn checked<T>(device: &wgpu::Device, create: impl FnOnce() -> T) -> Result<T, ()> {
    let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let result = create();
    let invalid = pollster::block_on(validation.pop()).is_some();
    let full = pollster::block_on(memory.pop()).is_some();
    if invalid || full { Err(()) } else { Ok(result) }
}
