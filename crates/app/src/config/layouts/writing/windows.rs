//! Native relative opens and renames. Each component is opened as the
//! reparse point itself and rejected if it is one. An open destination
//! excludes writers and deleters through validation and replacement.

use super::{FILE, FOLDER, Folder, Stage};
use std::fs::{File, OpenOptions};
use std::io::{self, Error, ErrorKind};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::path::Path;
use std::ptr::{null, null_mut};
use windows_sys::Wdk::Foundation::OBJECT_ATTRIBUTES;
use windows_sys::Wdk::Storage::FileSystem as nt;
use windows_sys::Win32::Foundation::{OBJ_CASE_INSENSITIVE, RtlNtStatusToDosError, UNICODE_STRING};
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::IO::IO_STATUS_BLOCK;

impl Folder {
    pub(super) fn layouts(config: &Path) -> io::Result<Self> {
        let root = OpenOptions::new().read(true).custom_flags(FILE_FLAG_BACKUP_SEMANTICS).open(config)?;
        Self(root).child(FOLDER)
    }

    pub(super) fn existing(&self, name: &str) -> io::Result<Self> {
        self.open(name, nt::FILE_OPEN, nt::FILE_DIRECTORY_FILE, FILE_GENERIC_READ).map(Self)
    }
    pub(super) fn exclusive(&self, name: &str) -> io::Result<File> {
        self.open(name, nt::FILE_CREATE, nt::FILE_DIRECTORY_FILE, FILE_GENERIC_READ | DELETE)
    }
    pub(super) fn child(&self, name: &str) -> io::Result<Self> {
        self.open(name, nt::FILE_OPEN_IF, nt::FILE_DIRECTORY_FILE, FILE_GENERIC_READ).map(Self)
    }

    pub(super) fn create(&self, name: &str) -> io::Result<File> {
        self.open(name, nt::FILE_CREATE, nt::FILE_NON_DIRECTORY_FILE, FILE_GENERIC_WRITE | DELETE)
    }

    pub(super) fn read(&self, name: &str) -> io::Result<File> {
        self.open(name, nt::FILE_OPEN, nt::FILE_NON_DIRECTORY_FILE, FILE_GENERIC_READ | DELETE)
    }

    fn open(&self, name: &str, disposition: u32, kind: u32, access: u32) -> io::Result<File> {
        let mut wide: Vec<u16> = name.encode_utf16().collect();
        let length = u16::try_from(wide.len() * 2).map_err(|_| ErrorKind::InvalidInput)?;
        let component = UNICODE_STRING { Length: length, MaximumLength: length, Buffer: wide.as_mut_ptr() };
        let attributes = OBJECT_ATTRIBUTES {
            Length: size_of::<OBJECT_ATTRIBUTES>() as u32,
            RootDirectory: self.0.as_raw_handle(),
            ObjectName: &component,
            Attributes: OBJ_CASE_INSENSITIVE,
            ..Default::default()
        };
        let mut handle = null_mut();
        let options = kind | nt::FILE_OPEN_REPARSE_POINT | nt::FILE_SYNCHRONOUS_IO_NONALERT;
        let share = if kind == nt::FILE_DIRECTORY_FILE {
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE
        } else {
            FILE_SHARE_READ
        };
        // SAFETY: the directory, counted string and out parameters live
        // through this synchronous call. No extended attributes.
        check(unsafe {
            nt::NtCreateFile(
                &mut handle,
                access,
                &attributes,
                &mut IO_STATUS_BLOCK::default(),
                null(),
                FILE_ATTRIBUTE_NORMAL,
                share,
                disposition,
                options,
                null(),
                0,
            )
        })?;
        // SAFETY: the successful open transferred one new handle to us.
        let file = unsafe { File::from_raw_handle(handle) };
        if file.metadata()?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(ErrorKind::InvalidInput.into());
        }
        Ok(file)
    }

    fn rename(&self, file: &File, name: &str) -> io::Result<()> {
        let wide: Vec<u16> = name.encode_utf16().collect();
        let bytes = wide.len() * 2;
        let size = size_of::<nt::FILE_RENAME_INFORMATION>() + bytes;
        let mut storage = vec![0usize; size.div_ceil(size_of::<usize>())];
        let request = storage.as_mut_ptr().cast::<nt::FILE_RENAME_INFORMATION>();
        // SAFETY: the allocation is pointer-aligned, zeroed (no replacement)
        // and includes the whole variable length UTF-16 tail.
        unsafe {
            (*request).RootDirectory = self.0.as_raw_handle();
            (*request).FileNameLength = bytes as u32;
            std::ptr::copy_nonoverlapping(
                wide.as_ptr(),
                std::ptr::addr_of_mut!((*request).FileName).cast(),
                wide.len(),
            );
            check(nt::NtSetInformationFile(
                file.as_raw_handle(),
                &mut IO_STATUS_BLOCK::default(),
                request.cast(),
                size as u32,
                nt::FileRenameInformation,
            ))
        }
    }
}

impl Stage {
    pub(super) fn publish(&mut self, name: &str) -> io::Result<()> {
        self.folder.rename(&self.file, name)?;
        self.name = name.into();
        Ok(())
    }

    pub(super) fn install(mut self, name: &str) -> io::Result<()> {
        self.folder.rename(&self.file, name)?;
        self.cleanup = false;
        Ok(())
    }

    pub(super) fn overwrite(self, name: &str) -> io::Result<()> {
        let old = match self.folder.read(name) {
            Ok(old) => old,
            Err(e) if e.kind() == ErrorKind::NotFound => return self.install(name),
            Err(e) => return Err(e),
        };
        let backup = super::super::super::files::temporary_name()?;
        let dir = Folder(self.folder.0.try_clone()?);
        dir.rename(&old, &backup)?;
        if let Err(error) = self.install(name) {
            let _ = dir.rename(&old, name);
            return Err(error);
        }
        let _ = remove(&old);
        Ok(())
    }

    pub(super) fn replace(
        self,
        old: File,
        _expected: &str,
        pending: super::assets::Pending,
    ) -> io::Result<Option<String>> {
        // The approved file is locked against writes and deletion. Move
        // that handle alone. A competing creation at either name wins.
        let backup = super::super::super::files::temporary_name()?;
        let dir = Folder(self.folder.0.try_clone()?);
        dir.rename(&old, &backup)?;
        if let Err(error) = self.install(FILE) {
            if dir.rename(&old, FILE).is_err() {
                return Ok(Some(backup));
            }
            return Err(error);
        }
        pending.commit();
        Ok(remove(&old).err().map(|_| backup))
    }
}

fn check(status: i32) -> io::Result<()> {
    if status >= 0 {
        return Ok(());
    }
    // SAFETY: a returned NTSTATUS, converted without dereferencing anything.
    Err(Error::from_raw_os_error(unsafe { RtlNtStatusToDosError(status) } as i32))
}

fn remove(file: &File) -> io::Result<()> {
    let disposition = nt::FILE_DISPOSITION_INFORMATION { DeleteFile: true };
    // SAFETY: the open handle allows deletion and the buffer matches the class.
    check(unsafe {
        nt::NtSetInformationFile(
            file.as_raw_handle(),
            &mut IO_STATUS_BLOCK::default(),
            (&raw const disposition).cast(),
            size_of_val(&disposition) as u32,
            nt::FileDispositionInformation,
        )
    })
}

impl Drop for Stage {
    fn drop(&mut self) {
        if self.cleanup
            && let Err(error) = remove(&self.file)
        {
            eprintln!("yori-app: removing {}: {error}", self.name);
        }
    }
}
