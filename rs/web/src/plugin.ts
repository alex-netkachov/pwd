// pwd as an app of the asljs editor: the file tree in the side panel, the
// editor's search over names and non-secret values, entries in tabs.

import {
  ICONS,
  element,
  icon,
  searchMatcher,
  tree,
  type EditorDocument,
  type EditorModel,
  type EditorPluginFactory,
  type EditorTreeItem,
} from 'asljs-ui-editor';

import { entryView, resolve, type EntryView } from './entry-view.ts';
import { display, isHidden, type Vault } from './vault.ts';

export const APP_ICON = icon(
  '<circle cx="8" cy="15" r="4"/><path d="m10.8 12.2 8.2-8.2M15 7l3 3M18 4l2 2"/>',
);
const LOCK_ICON = icon(
  '<rect x="5" y="11" width="14" height="10" rx="2"/><path d="M8 11V7a4 4 0 0 1 8 0v4"/>',
);

interface EntryData {
  path: string[];
}

export interface VaultPlugin {
  factory: EditorPluginFactory;
  /** Call after the vault changed elsewhere. */
  changed: () => Promise<void>;
}

/** Locks by reloading the page: nothing decrypted survives a reload. */
export function lock(): void {
  location.reload();
}

export function vaultPlugin(vault: Vault): VaultPlugin {
  const files = element('div', 'pwd-files');
  const views = new Map<string, EntryView>();
  let renderFiles: () => void = () => {};

  const factory: EditorPluginFactory = ({ id, model }) => {
    const documentOf = (path: string[]): EditorDocument => ({
      // ids carry the encrypted path, so no plain name ends up in them
      id: `${id}:${vault.encrypt(path).join('/')}`,
      title: path[path.length - 1],
      data: { path } satisfies EntryData,
    });

    const items = (): EditorTreeItem[] => {
      const root: EditorTreeItem[] = [];
      const folders = new Map<string, EditorTreeItem[]>([['', root]]);
      for (const item of vault.items) {
        if (item.path.some(isHidden)) continue;
        const parent = folders.get(item.path.slice(0, -1).join('/')) ?? root;
        const name = item.path[item.path.length - 1];
        if (item.folder) {
          const children: EditorTreeItem[] = [];
          folders.set(item.path.join('/'), children);
          parent.push({ name, children });
        } else {
          parent.push({ name, document: documentOf(item.path) });
        }
      }
      const sort = (list: EditorTreeItem[]) => {
        list.sort(
          (a, b) =>
            Number(a.children === undefined) - Number(b.children === undefined) ||
            a.name.localeCompare(b.name),
        );
        list.forEach(item => item.children && sort(item.children));
      };
      sort(root);
      return root;
    };

    const addEntry = async () => {
      const input = prompt('New entry (use / for folders):');
      if (input === null || input.trim() === '') return;
      const target = resolve([], input.trim());
      if (target.length === 0) return;
      if (vault.find(target) !== undefined) {
        alert(`${display(target)} already exists.`);
        return;
      }
      await vault.write(target, '', null);
      renderFiles();
      model.open(documentOf(target));
    };

    renderFiles = () => {
      const toolbar = element('div', 'pwd-toolbar');
      const add = element('button', 'pwd-button', 'New entry…');
      add.addEventListener('click', () => void addEntry());
      toolbar.append(add);
      const parts: HTMLElement[] = [toolbar, tree(model, items())];
      if (vault.undecryptable > 0) {
        parts.push(
          element(
            'p',
            'pwd-note',
            `${vault.undecryptable} entries do not decrypt with this password and are hidden.`,
          ),
        );
      }
      files.replaceChildren(...parts);
    };

    const renderDocument = (document: EditorDocument, editor: EditorModel): HTMLElement => {
      const { path } = document.data as EntryData;
      const forget = () => {
        views.delete(document.id);
        editor.close(document.id);
      };
      const view = entryView({
        vault,
        path,
        renamed: to => {
          forget();
          renderFiles();
          editor.open(documentOf(to));
        },
        deleted: () => {
          forget();
          renderFiles();
        },
      });
      views.set(document.id, view);
      return view.element;
    };

    return {
      id,
      title: 'Vault',
      icon: APP_ICON,
      operations: [
        {
          id: 'files',
          title: 'Files',
          icon: ICONS.list,
          render: () => {
            renderFiles();
            return files;
          },
        },
        {
          id: 'lock',
          title: 'Lock',
          icon: LOCK_ICON,
          placement: 'end',
          action: lock,
          render: () => element('div'),
        },
      ],
      renderDocument,
      search: async query => {
        const matches = searchMatcher(query);
        return vault.search(matches).map(found => ({
          document: documentOf(found.path),
          title: display(found.path),
          detail: found.detail,
        }));
      },
    };
  };

  return {
    factory,
    changed: async () => {
      await vault.reload();
      renderFiles();
      await Promise.all([...views.values()].map(view => view.refresh()));
    },
  };
}
