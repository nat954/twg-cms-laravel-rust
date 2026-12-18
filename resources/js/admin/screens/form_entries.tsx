import { Link, router } from '@inertiajs/react';
import { useState } from 'react';
import { api, query, type Json } from '../api';
import { allows, useSession } from '../session';
import {
    Badge,
    Button,
    confirmAction,
    formatDate,
    Input,
    Loading,
    Modal,
    PageHeader,
    Pager,
    Table,
    useAction,
    useLoad,
} from '../ui';

type View = 'all' | 'unread' | 'starred' | 'spam' | 'trash';

const views: [View, string][] = [
    ['all', 'All'],
    ['unread', 'Unread'],
    ['starred', 'Starred'],
    ['spam', 'Spam'],
    ['trash', 'Trash'],
];

function filtersFor(view: View): Record<string, string | undefined> {
    switch (view) {
        case 'unread':
            return { unread: '1' };
        case 'starred':
            return { starred: '1' };
        case 'spam':
        case 'trash':
            return { status: view };
        default:
            return {};
    }
}

export function FormEntries({ id, open }: { id: number; open: number | null }) {
    const [view, setView] = useState<View>('all');
    const [page, setPage] = useState(1);
    const [search, setSearch] = useState('');
    const { data, error, reload } = useLoad(
        `/forms/${id}/entries${query({ ...filtersFor(view), page, search, per_page: 25 })}`,
    );
    const { run } = useAction();
    const builds = allows(useSession(), 'forms.manage');

    if (!data) {
        return <Loading error={error} />;
    }

    const form = data.form;
    const shownFields = form.fields.filter((field: Json) => field.name && field.type !== 'hidden').slice(0, 3);
    const openEntry = (entry: number | null) =>
        router.visit(entry ? `/admin/forms/${id}/entries/${entry}` : `/admin/forms/${id}/entries`, {
            preserveScroll: true,
            preserveState: true,
        });

    const star = (entry: Json) =>
        void run(() => api('PUT', `/form-entries/${entry.id}`, { starred: !entry.starred })).then(reload);

    return (
        <div className="flex flex-col gap-4">
            <PageHeader
                title={`${form.title}: entries`}
                actions={
                    <>
                        {builds && (
                            <Link href={`/admin/forms/${id}`} className="text-sm text-zinc-600 hover:underline">
                                Edit form
                            </Link>
                        )}
                        <a
                            href={`/admin/api/forms/${id}/entries/export`}
                            className="rounded-lg border border-zinc-300 bg-white px-3 py-2 text-sm font-medium text-zinc-800 shadow-xs hover:bg-zinc-50"
                        >
                            Export CSV
                        </a>
                    </>
                }
            />
            <div className="flex flex-wrap items-center justify-between gap-3">
                <nav className="flex gap-1 rounded-lg bg-zinc-100 p-1 text-sm">
                    {views.map(([value, label]) => (
                        <button
                            key={value}
                            type="button"
                            className={`cursor-pointer rounded-md px-3 py-1 transition ${view === value ? 'bg-white font-medium text-zinc-900 shadow-xs' : 'text-zinc-500 hover:text-zinc-800'}`}
                            onClick={() => {
                                setView(value);
                                setPage(1);
                            }}
                        >
                            {label}
                        </button>
                    ))}
                </nav>
                <Input
                    className="max-w-xs"
                    placeholder="Search answers…"
                    value={search}
                    onChange={(event) => {
                        setSearch(event.target.value);
                        setPage(1);
                    }}
                />
            </div>
            <Table
                rows={data.data}
                empty={view === 'all' ? 'No entries yet.' : 'No entries here.'}
                columns={[
                    {
                        label: '',
                        className: 'w-8',
                        render: (entry) => (
                            <button
                                type="button"
                                aria-label={entry.starred ? 'Unstar' : 'Star'}
                                className={`cursor-pointer text-lg leading-none ${entry.starred ? 'text-amber-500' : 'text-zinc-300 hover:text-amber-400'}`}
                                onClick={() => star(entry)}
                            >
                                {entry.starred ? '★' : '☆'}
                            </button>
                        ),
                    },
                    ...shownFields.map((field: Json) => ({
                        label: field.label || field.name,
                        render: (entry: Json) => {
                            const answer = entry.answers.find((candidate: Json) => candidate.name === field.name);

                            return (
                                <button
                                    type="button"
                                    className={`max-w-56 cursor-pointer truncate text-left hover:underline ${entry.read ? 'text-zinc-700' : 'font-semibold text-zinc-900'}`}
                                    onClick={() => openEntry(entry.id)}
                                >
                                    {answer?.display || '—'}
                                </button>
                            );
                        },
                    })),
                    {
                        label: 'Submitted',
                        render: (entry) => (
                            <span className="flex items-center gap-2 text-zinc-600">
                                {formatDate(entry.created_at)}
                                {!entry.read && <Badge tone="amber">New</Badge>}
                            </span>
                        ),
                    },
                    {
                        label: '',
                        className: 'text-right',
                        render: (entry) => (
                            <Button variant="ghost" onClick={() => openEntry(entry.id)}>
                                Open
                            </Button>
                        ),
                    },
                ]}
            />
            <Pager meta={data.meta} onPage={setPage} />
            {open && (
                <EntryDialog
                    id={open}
                    onClose={() => {
                        openEntry(null);
                        reload();
                    }}
                    onChanged={reload}
                />
            )}
        </div>
    );
}

function EntryDialog({ id, onClose, onChanged }: { id: number; onClose: () => void; onChanged: () => void }) {
    const { data, error, reload } = useLoad(`/form-entries/${id}`);
    const { run, busy } = useAction();

    const change = (patch: Json, done: string) =>
        void run(() => api('PUT', `/form-entries/${id}`, patch), done).then(() => {
            reload();
            onChanged();
        });

    return (
        <Modal wide title={data ? `Entry #${id}` : 'Entry'} onClose={onClose}>
            {!data ? (
                <Loading error={error} />
            ) : (
                <>
                    <div className="flex flex-wrap items-center gap-2 text-sm text-zinc-500">
                        <span>{formatDate(data.data.created_at)}</span>
                        {data.data.status !== 'active' && <Badge tone="red">{data.data.status}</Badge>}
                        {data.data.starred && <Badge tone="amber">Starred</Badge>}
                    </div>
                    <dl className="divide-y divide-zinc-100 rounded-xl border border-zinc-200">
                        {data.data.answers.length === 0 && <p className="p-4 text-sm text-zinc-500">No answers.</p>}
                        {data.data.answers.map((answer: Json) => (
                            <div key={answer.name} className="grid gap-1 px-4 py-3 sm:grid-cols-[12rem_1fr]">
                                <dt className="text-sm font-medium text-zinc-600">{answer.label}</dt>
                                <dd className="text-sm break-words whitespace-pre-line text-zinc-900">
                                    {answer.type === 'file'
                                        ? (answer.value as Json[]).map((file, index) => (
                                              <a
                                                  key={index}
                                                  href={`/admin/api/form-entries/${id}/files/${answer.name}/${index}`}
                                                  className="mr-3 inline-flex items-center gap-1 text-emerald-800 hover:underline"
                                              >
                                                  ⤓ {file.name}
                                                  <span className="text-xs text-zinc-500">
                                                      ({Math.ceil(file.size / 1024)} KB)
                                                  </span>
                                              </a>
                                          ))
                                        : answer.display}
                                </dd>
                            </div>
                        ))}
                    </dl>
                    <dl className="grid gap-x-4 gap-y-1 text-xs text-zinc-500 sm:grid-cols-[8rem_1fr]">
                        {data.data.source_url && (
                            <>
                                <dt>Sent from</dt>
                                <dd className="break-all">{data.data.source_url}</dd>
                            </>
                        )}
                        {data.data.ip && (
                            <>
                                <dt>IP address</dt>
                                <dd>{data.data.ip}</dd>
                            </>
                        )}
                        {data.data.user_agent && (
                            <>
                                <dt>Browser</dt>
                                <dd className="break-all">{data.data.user_agent}</dd>
                            </>
                        )}
                    </dl>
                    <div className="flex flex-wrap justify-between gap-2 border-t border-zinc-100 pt-4">
                        <div className="flex flex-wrap gap-2">
                            <Button
                                disabled={busy}
                                onClick={() =>
                                    change(
                                        { starred: !data.data.starred },
                                        data.data.starred ? 'Unstarred.' : 'Starred.',
                                    )
                                }
                            >
                                {data.data.starred ? 'Unstar' : 'Star'}
                            </Button>
                            <Button disabled={busy} onClick={() => change({ read: false }, 'Marked unread.')}>
                                Mark unread
                            </Button>
                            {data.data.status === 'active' ? (
                                <>
                                    <Button
                                        disabled={busy}
                                        onClick={() => change({ status: 'spam' }, 'Moved to spam.')}
                                    >
                                        Spam
                                    </Button>
                                    <Button
                                        disabled={busy}
                                        onClick={() => change({ status: 'trash' }, 'Moved to the trash.')}
                                    >
                                        Trash
                                    </Button>
                                </>
                            ) : (
                                <Button disabled={busy} onClick={() => change({ status: 'active' }, 'Restored.')}>
                                    {data.data.status === 'spam' ? 'Not spam' : 'Restore'}
                                </Button>
                            )}
                        </div>
                        <Button
                            variant="danger"
                            disabled={busy}
                            onClick={async () =>
                                (await confirmAction({
                                    title: `Delete entry #${id}?`,
                                    message: 'The entry and its uploaded files are deleted for good.',
                                    confirmLabel: 'Delete entry',
                                    danger: true,
                                })) &&
                                void run(() => api('DELETE', `/form-entries/${id}`), 'Deleted.').then(
                                    (done) => done && onClose(),
                                )
                            }
                        >
                            Delete
                        </Button>
                    </div>
                </>
            )}
        </Modal>
    );
}
