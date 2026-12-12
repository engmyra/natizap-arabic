//! The storage page's work on the log: scanning what attachments
//! take, finding duplicates, and deleting files so their messages
//! show as not downloaded again. All of it off the UI thread.

use std::collections::{HashMap, HashSet};

use gpui::{App, AppContext as _, Context, Task};
use natizap_protocol::ChatId;

use super::{Input, MessageLog};
use crate::message::MessageChange;
use crate::storage::{self, DuplicateGroup, ScanRoots, StorageReport, StoredFile};

impl MessageLog {
    /// What downloaded attachments take, scanned off the UI thread.
    /// `titles` names chats by address and `locked` is every address
    /// the locked chats go by, as the chat list knows them.
    pub(crate) fn storage_scan(
        &self,
        titles: HashMap<ChatId, String>,
        locked: HashSet<ChatId>,
        cx: &App,
    ) -> Task<StorageReport> {
        let store_path = self.store_path.clone();
        let roots = ScanRoots {
            media_dir: self.media_dir.clone(),
            download_folder: self.prefs.media_copies.clone(),
            account_folder: self.account_folder.clone(),
        };
        cx.background_spawn(async move { storage::scan(&store_path, &roots, &titles, &locked) })
    }

    /// The duplicate groups among `files`, hashed off the UI thread;
    /// the flag says the hashing cap left some ungrouped.
    pub(crate) fn storage_duplicates(
        &self,
        files: Vec<StoredFile>,
        cx: &App,
    ) -> Task<(Vec<DuplicateGroup>, bool)> {
        cx.background_spawn(async move { storage::duplicates(&files) })
    }

    /// Deletes `files` off the UI thread and clears every recorded
    /// path to them, so their messages can be downloaded again;
    /// they do not download on their own after this, as one the
    /// user stopped does not. Returns how many went and what that
    /// freed.
    pub(crate) fn delete_stored(
        &mut self,
        files: Vec<StoredFile>,
        cx: &mut Context<Self>,
    ) -> Task<(usize, u64)> {
        for file in &files {
            if let Some(id) = &file.message_id {
                self.stopped.insert(id.clone());
            }
        }
        let paths: Vec<_> = files.iter().map(|file| file.path.clone()).collect();
        let deleting = cx.background_spawn(async move { storage::delete_files(&files) });
        let inputs = self.inputs.clone();
        cx.spawn(async move |log, cx| {
            let deleted = deleting.await;
            for path in paths {
                let _ = inputs.try_send(Input::from(MessageChange::MediaForgotten { file: path }));
            }
            let _ = log.update(cx, |_, cx| cx.notify());
            deleted
        })
    }
}
