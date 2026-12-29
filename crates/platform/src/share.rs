//! Handing files to the share window of Windows, where the user picks who gets them.
use crate::util::hwnd;
use windows::core::*;
use windows::ApplicationModel::DataTransfer::{DataRequestedEventArgs, DataTransferManager};
use windows::Foundation::TypedEventHandler;
use windows::Storage::{IStorageItem, StorageFile, StorageFolder};
use windows::Win32::UI::Shell::IDataTransferManagerInterop;

/// Files and folders in the form the share window takes them.
pub struct Parcel(Vec<AgileReference<IStorageItem>>);

/// Slow; for a worker thread. Leaves out what is not there.
pub fn pack(paths: &[String]) -> Option<Parcel> {
    let one = |p: &String| -> Result<AgileReference<IStorageItem>> {
        let h = HSTRING::from(p.as_str());
        let item: IStorageItem = if std::path::Path::new(p).is_dir() { StorageFolder::GetFolderFromPathAsync(&h)?.join()?.cast()? } else { StorageFile::GetFileFromPathAsync(&h)?.join()?.cast()? };
        AgileReference::new(&item)
    };
    let v: Vec<_> = paths.iter().filter_map(|p| one(p).ok()).collect();
    (!v.is_empty()).then_some(Parcel(v))
}

/// Open the share window over `win`, which has to be ours, in front, and of this thread.
pub fn show(win: isize, title: &str, parcel: Parcel) -> Result<()> {
    unsafe {
        let interop = factory::<DataTransferManager, IDataTransferManagerInterop>()?;
        let m: DataTransferManager = interop.GetForWindow(hwnd(win))?;
        let title = HSTRING::from(title);
        let token = std::sync::Arc::new(std::sync::Mutex::new(None));
        let mine = token.clone();
        *token.lock().unwrap() = Some(m.DataRequested(&TypedEventHandler::<DataTransferManager, DataRequestedEventArgs>::new(move |m, args| {
            // Once for each time it is opened.
            if let (Some(m), Some(t)) = (m.as_ref(), mine.lock().unwrap().take()) {
                let _ = m.RemoveDataRequested(t);
            }
            let Some(args) = args.as_ref() else { return Ok(()) };
            let data = args.Request()?.Data()?;
            data.Properties()?.SetTitle(&title)?;
            let items: windows_collections::IIterable<IStorageItem> = parcel.0.iter().filter_map(|i| i.resolve().ok()).map(Some).collect::<Vec<_>>().into();
            data.SetStorageItemsReadOnly(&items)
        }))?);
        interop.ShowShareUIForWindow(hwnd(win))
    }
}
