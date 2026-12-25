//! The one graphics effect we use, described to the Windows compositor. The usual way to describe effects is the
//! Win2D library. For a single effect these few functions do the same.
use std::cell::RefCell;
use windows::Foundation::{IPropertyValue, PropertyValue};
use windows::Graphics::Effects::*;
use windows::UI::Composition::CompositionEffectSourceParameter;
use windows::Win32::Foundation::{E_BOUNDS, E_NOTIMPL};
use windows::Win32::Graphics::Direct2D::{CLSID_D2D1ColorMatrix, Common::D2D1_COLORMATRIX_ALPHA_MODE_PREMULTIPLIED};
use windows::Win32::System::WinRT::Graphics::Direct2D::*;
use windows::core::*;

#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct Matrix { values: [IPropertyValue; 3], source: IGraphicsEffectSource, name: RefCell<HSTRING> }

/// Its source is called `back`.
pub(crate) fn matrix(m: &[f32; 20]) -> Result<IGraphicsEffect> {
    // In the order Direct2D numbers them: the matrix, how alpha is treated, and whether the result is clamped.
    let values = [PropertyValue::CreateSingleArray(m)?.cast()?, PropertyValue::CreateUInt32(D2D1_COLORMATRIX_ALPHA_MODE_PREMULTIPLIED.0 as u32)?.cast()?, PropertyValue::CreateBoolean(true)?.cast()?];
    Ok(Matrix { values, source: CompositionEffectSourceParameter::Create(h!("back"))?.cast()?, name: RefCell::default() }.into())
}

impl IGraphicsEffect_Impl for Matrix_Impl {
    fn Name(&self) -> Result<HSTRING> { Ok(self.name.borrow().clone()) }
    fn SetName(&self, n: &HSTRING) -> Result<()> { *self.name.borrow_mut() = n.clone(); Ok(()) }
}
impl IGraphicsEffectSource_Impl for Matrix_Impl {}
impl IGraphicsEffectD2D1Interop_Impl for Matrix_Impl {
    fn GetEffectId(&self) -> Result<GUID> { Ok(CLSID_D2D1ColorMatrix) }
    fn GetNamedPropertyMapping(&self, _: &PCWSTR, _: *mut u32, _: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING) -> Result<()> { Err(E_NOTIMPL.into()) }
    fn GetPropertyCount(&self) -> Result<u32> { Ok(self.values.len() as u32) }
    fn GetProperty(&self, i: u32) -> Result<IPropertyValue> { self.values.get(i as usize).cloned().ok_or(E_BOUNDS.into()) }
    fn GetSource(&self, i: u32) -> Result<IGraphicsEffectSource> { if i == 0 { Ok(self.source.clone()) } else { Err(E_BOUNDS.into()) } }
    fn GetSourceCount(&self) -> Result<u32> { Ok(1) }
}
