//! Core Audio's object model, shared by recording and call detection: reading properties and listening for changes.

use std::ffi::c_void;
use std::ptr::NonNull;

use block2::RcBlock;
use objc2_core_audio::{
    AudioObjectAddPropertyListenerBlock, AudioObjectGetPropertyData, AudioObjectGetPropertyDataSize, AudioObjectID,
    AudioObjectPropertyAddress, AudioObjectPropertyScope, AudioObjectPropertySelector,
    AudioObjectRemovePropertyListenerBlock, kAudioHardwarePropertyProcessObjectList,
    kAudioHardwarePropertyTranslatePIDToProcessObject, kAudioObjectPropertyElementMain,
    kAudioObjectPropertyScopeGlobal, kAudioObjectSystemObject,
};
use objc2_core_foundation::{CFRetained, CFString};

use crate::{Error, Result};

pub(crate) const SYSTEM_OBJECT: AudioObjectID = kAudioObjectSystemObject as AudioObjectID;

/// Runs a closure on Core Audio's notification thread whenever one property changes, until dropped.
pub(crate) struct PropertyListener {
    object: AudioObjectID,
    address: AudioObjectPropertyAddress,
    block: RcBlock<dyn Fn(u32, NonNull<AudioObjectPropertyAddress>)>,
}

impl PropertyListener {
    /// `on_change` should only note the change; the thread that owns the state reacts to it.
    pub(crate) fn start(
        object: AudioObjectID,
        selector: AudioObjectPropertySelector,
        on_change: impl Fn() + Send + Sync + 'static,
    ) -> Result<Self> {
        let address = build_property_address(selector);
        let block: RcBlock<dyn Fn(u32, NonNull<AudioObjectPropertyAddress>)> =
            RcBlock::new(move |_count: u32, _addresses: NonNull<AudioObjectPropertyAddress>| on_change());
        // SAFETY: `address` outlives the call; Core Audio retains the block until it is removed.
        let status = unsafe {
            AudioObjectAddPropertyListenerBlock(object, NonNull::from(&address), None, RcBlock::as_ptr(&block))
        };
        match status {
            0 => Ok(Self { object, address, block }),
            _ => Err(Error::Internal(format!(
                "listening to {selector:#x} on {object} failed with status {status}"
            ))),
        }
    }
}

impl Drop for PropertyListener {
    fn drop(&mut self) {
        // SAFETY: the same object, address and block that `start` registered; a device already gone only fails.
        unsafe {
            AudioObjectRemovePropertyListenerBlock(
                self.object,
                NonNull::from(&self.address),
                None,
                RcBlock::as_ptr(&self.block),
            );
        }
    }
}

/// Core Audio's object for this app's own process, once it does audio I/O.
pub(crate) fn find_own_audio_object() -> Option<AudioObjectID> {
    let pid = std::process::id() as i32;
    let mut object: AudioObjectID = 0;
    let mut size = size_of::<AudioObjectID>() as u32;
    let address = build_property_address(kAudioHardwarePropertyTranslatePIDToProcessObject);
    // SAFETY: The qualifier is a pid and the output is one AudioObjectID.
    let status = unsafe {
        AudioObjectGetPropertyData(
            SYSTEM_OBJECT,
            NonNull::from(&address),
            size_of::<i32>() as u32,
            (&pid as *const i32).cast(),
            NonNull::from(&mut size),
            NonNull::from(&mut object).cast(),
        )
    };
    (status == 0 && object != 0).then_some(object)
}

/// Core Audio's object for every process doing audio I/O now.
pub(crate) fn list_audio_processes() -> Result<Vec<AudioObjectID>> {
    read_property_vec::<AudioObjectID>(SYSTEM_OBJECT, kAudioHardwarePropertyProcessObjectList)
}

pub(crate) fn build_property_address(selector: AudioObjectPropertySelector) -> AudioObjectPropertyAddress {
    build_property_address_in(selector, kAudioObjectPropertyScopeGlobal)
}

fn build_property_address_in(
    selector: AudioObjectPropertySelector,
    scope: AudioObjectPropertyScope,
) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: scope,
        mElement: kAudioObjectPropertyElementMain,
    }
}

pub(crate) fn read_property_value<T: Copy + Default>(
    object: AudioObjectID,
    selector: AudioObjectPropertySelector,
) -> Result<T> {
    let mut value = T::default();
    let mut size = size_of::<T>() as u32;
    let mut address = build_property_address(selector);
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&mut address),
            0,
            std::ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut value).cast::<c_void>(),
        )
    };
    if status == 0 && size as usize == size_of::<T>() {
        Ok(value)
    } else {
        Err(Error::Internal(format!(
            "CoreAudio property {selector:#x} failed with status {status} and size {size}"
        )))
    }
}

pub(crate) fn read_property_vec<T: Copy + Default>(
    object: AudioObjectID,
    selector: AudioObjectPropertySelector,
) -> Result<Vec<T>> {
    read_property_vec_in(object, selector, kAudioObjectPropertyScopeGlobal)
}

pub(crate) fn read_property_vec_in<T: Copy + Default>(
    object: AudioObjectID,
    selector: AudioObjectPropertySelector,
    scope: AudioObjectPropertyScope,
) -> Result<Vec<T>> {
    let mut address = build_property_address_in(selector, scope);
    let mut size = 0;
    let status = unsafe {
        AudioObjectGetPropertyDataSize(
            object,
            NonNull::from(&mut address),
            0,
            std::ptr::null(),
            NonNull::from(&mut size),
        )
    };
    if status != 0 {
        return Err(Error::Internal(format!(
            "CoreAudio property size {selector:#x} failed with status {status}"
        )));
    }
    if !(size as usize).is_multiple_of(size_of::<T>()) {
        return Err(Error::Internal(format!(
            "CoreAudio property {selector:#x} had invalid size {size}"
        )));
    }
    let mut values = vec![T::default(); size as usize / size_of::<T>()];
    if values.is_empty() {
        return Ok(values);
    }
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&mut address),
            0,
            std::ptr::null(),
            NonNull::from(&mut size),
            NonNull::new(values.as_mut_ptr().cast::<c_void>())
                .ok_or_else(|| Error::Internal("CoreAudio returned a null output buffer".into()))?,
        )
    };
    if status == 0 {
        values.truncate(size as usize / size_of::<T>());
        Ok(values)
    } else {
        Err(Error::Internal(format!(
            "CoreAudio property {selector:#x} failed with status {status}"
        )))
    }
}

pub(crate) fn read_property_string(object: AudioObjectID, selector: AudioObjectPropertySelector) -> Option<String> {
    let mut raw: *const CFString = std::ptr::null();
    let mut size = size_of::<*const CFString>() as u32;
    let mut address = build_property_address(selector);
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&mut address),
            0,
            std::ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut raw).cast::<c_void>(),
        )
    };
    if status != 0 || size as usize != size_of::<*const CFString>() {
        return None;
    }
    let ptr = NonNull::new(raw.cast_mut())?;
    let cf_string = unsafe { CFRetained::from_raw(ptr) };
    let value = cf_string.to_string();
    (!value.is_empty()).then_some(value)
}
