//! Each frame writes one aligned array. Bind once per sampled view and
//! sampler within the frame, retaining the buffer for a window that replays its draws.
use super::super::checked;
use crate::model::look::MAX_STOPS;
use std::collections::HashMap;
use std::num::NonZeroU64;

pub(super) type Values = [[f32; 4]; 6 + 2 * MAX_STOPS];
const SIZE: usize = size_of::<Values>();

pub(super) struct Uniforms {
    pub layout: wgpu::BindGroupLayout,
    stride: usize,
    buffer: Option<wgpu::Buffer>,
    bytes: Vec<u8>,
    bindings: HashMap<(wgpu::TextureView, wgpu::Sampler), wgpu::BindGroup>,
}

impl Uniforms {
    pub fn new(device: &wgpu::Device) -> Self {
        let alignment = device.limits().min_uniform_buffer_offset_alignment as usize;
        let stride = SIZE.next_multiple_of(alignment);
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("paint"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: NonZeroU64::new(SIZE as u64),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        Self { layout, stride, buffer: None, bytes: Vec::new(), bindings: HashMap::new() }
    }

    pub fn begin(&mut self, device: &wgpu::Device, count: usize) -> Result<(), ()> {
        let size = self.stride.checked_mul(count).ok_or(())?;
        if size as u64 > device.limits().max_buffer_size.min(u32::MAX.into()) {
            return Err(());
        }
        self.bytes.try_reserve_exact(size).map_err(|_| ())?;
        if self.buffer.as_ref().is_none_or(|b| b.size() < size as u64) {
            self.buffer = Some(checked(device, || {
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("paint uniforms"),
                    size: size as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            })?);
        }
        Ok(())
    }

    pub fn add(
        &mut self,
        device: &wgpu::Device,
        texture: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
        values: &Values,
    ) -> Result<(wgpu::BindGroup, u32), ()> {
        let offset = self.bytes.len();
        self.bytes.extend_from_slice(bytemuck::cast_slice(values));
        self.bytes.resize(offset + self.stride, 0);
        let buffer = self.buffer.as_ref().ok_or(())?;
        let group = match self.bindings.entry((texture.clone(), sampler.clone())) {
            std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert(Self::bind(device, &self.layout, buffer, texture, sampler)?)
            }
        };
        Ok((group.clone(), offset as u32))
    }

    pub fn recycle(&mut self, buffer: wgpu::Buffer) {
        if self.buffer.as_ref().is_none_or(|current| current.size() < buffer.size()) {
            self.buffer = Some(buffer);
        }
    }

    pub fn detach(&mut self) -> Option<wgpu::Buffer> {
        self.buffer.take()
    }

    pub fn bind(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        buffer: &wgpu::Buffer,
        texture: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
    ) -> Result<wgpu::BindGroup, ()> {
        let binding = wgpu::BufferBinding { buffer, offset: 0, size: NonZeroU64::new(SIZE as u64) };
        checked(device, || {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("paint"),
                layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Buffer(binding) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(texture) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(sampler) },
                ],
            })
        })
    }

    pub fn flush(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> Result<(), ()> {
        self.bindings.clear();
        if self.bytes.is_empty() {
            return Ok(());
        }
        let buffer = self.buffer.as_ref().ok_or(())?;
        let result = checked(device, || queue.write_buffer(buffer, 0, &self.bytes));
        self.bytes.clear();
        result
    }
}

#[test]
#[ignore = "requires a graphics adapter"]
fn oversized_requests_fail_without_losing_the_reusable_buffer() {
    let gpu = crate::ui::gpu::Gpu::new(wgpu::Instance::default(), None).unwrap();
    let mut uniforms = Uniforms::new(&gpu.device);
    uniforms.begin(&gpu.device, 4096).unwrap();
    let before = uniforms.buffer.clone().unwrap();
    assert!(uniforms.begin(&gpu.device, usize::MAX).is_err());
    uniforms.begin(&gpu.device, 4096).unwrap();
    assert_eq!(uniforms.buffer.unwrap(), before);
}
