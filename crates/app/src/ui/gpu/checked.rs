//! Contain recoverable allocation and validation errors on the render thread.
pub(in crate::ui) fn checked<T>(device: &wgpu::Device, create: impl FnOnce() -> T) -> Result<T, ()> {
    let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
    let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let result = create();
    let invalid = pollster::block_on(validation.pop()).is_some();
    let full = pollster::block_on(memory.pop()).is_some();
    let failed = pollster::block_on(internal.pop()).is_some();
    if invalid || full || failed { Err(()) } else { Ok(result) }
}
