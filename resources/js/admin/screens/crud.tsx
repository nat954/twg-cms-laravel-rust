import { useState, type ReactNode } from 'react';
import { api, query, type Json } from '../api';
import { FieldSet } from '../fields';
import {
    Button,
    confirmAction,
    Checkbox,
    Input,
    Labeled,
    LinkButton,
    Loading,
    Modal,
    PageHeader,
    Pager,
    Select,
    Table,
    Textarea,
    useAction,
    useLoad,
    type Column,
} from '../ui';

export interface FormField {
    name: string;
    label: string;
    kind?: 'text' | 'textarea' | 'checkbox' | 'select' | 'number' | 'password' | 'checks';
    options?: { value: string; label: string }[];
    hint?: string;
    required?: boolean;
    /** Only asked for when creating, such as a slug that never changes. */
    onlyNew?: boolean;
    initial?: Json;
}

interface CrudProps {
    title: string;
    description?: string;
    path: string;
    /** Sent with the list request, such as the taxonomy whose terms are listed. */
    params?: Record<string, string>;
    idKey?: string;
    columns: Column[];
    fields: FormField[];
    searchable?: boolean;
    canEdit?: boolean | ((row: Json) => boolean);
    /** Opens a full page to edit a row or add one, in place of the dialog. */
    editHref?: (row: Json) => string;
    newHref?: string;
    canDelete?: (row: Json) => boolean;
    newLabel?: string;
    toBody?: (values: Json, editing: Json) => Json;
    onSaved?: (response: Json, editing: Json) => void;
    extra?: ReactNode;
}

/** A list with a create and edit dialog, for resources with simple forms. */
export function Crud({ idKey = 'id', canEdit = true, ...props }: CrudProps) {
    const [page, setPage] = useState(1);
    const [search, setSearch] = useState('');
    const { data, error, reload } = useLoad(`${props.path}${query({ ...props.params, page, search })}`);
    const [editing, setEditing] = useState<Json>(undefined);
    const { run } = useAction();

    if (!data) {
        return <Loading error={error} />;
    }

    const columns: Column[] = [
        ...props.columns,
        {
            label: '',
            className: 'text-right whitespace-nowrap',
            render: (row) => (
                <div className="flex justify-end gap-1">
                    {(typeof canEdit === 'function' ? canEdit(row) : canEdit) &&
                        (props.editHref ? (
                            <LinkButton variant="ghost" href={props.editHref(row)}>
                                Edit
                            </LinkButton>
                        ) : (
                            <Button variant="ghost" onClick={() => setEditing(row)}>
                                Edit
                            </Button>
                        ))}
                    {(props.canDelete?.(row) ?? true) && (
                        <Button
                            variant="ghost"
                            className="text-red-700"
                            onClick={async () => {
                                const agreed = await confirmAction({
                                    title: 'Delete this for good?',
                                    message: 'This cannot be undone.',
                                    confirmLabel: 'Delete',
                                    danger: true,
                                });

                                if (agreed) {
                                    void run(() => api('DELETE', `${props.path}/${row[idKey]}`), 'Deleted.').then(
                                        reload,
                                    );
                                }
                            }}
                        >
                            Delete
                        </Button>
                    )}
                </div>
            ),
        },
    ];

    return (
        <div className="flex flex-col gap-4">
            <PageHeader
                title={props.title}
                description={props.description}
                actions={
                    props.newHref ? (
                        <LinkButton variant="primary" href={props.newHref}>
                            {props.newLabel ?? 'Add new'}
                        </LinkButton>
                    ) : (
                        <Button variant="primary" onClick={() => setEditing(null)}>
                            {props.newLabel ?? 'Add new'}
                        </Button>
                    )
                }
            />
            {props.extra}
            {props.searchable && (
                <Input
                    className="max-w-xs"
                    placeholder="Search…"
                    value={search}
                    onChange={(event) => {
                        setSearch(event.target.value);
                        setPage(1);
                    }}
                />
            )}
            <Table columns={columns} rows={data.data} />
            <Pager meta={data.meta} onPage={setPage} />
            {editing !== undefined && (
                <CrudForm
                    {...props}
                    idKey={idKey}
                    editing={editing}
                    definitions={data.field_definitions ?? []}
                    onClose={() => setEditing(undefined)}
                    onDone={() => {
                        setEditing(undefined);
                        reload();
                    }}
                />
            )}
        </div>
    );
}

function CrudForm({
    editing,
    definitions,
    onClose,
    onDone,
    ...props
}: CrudProps & { idKey: string; editing: Json; definitions: Json[]; onClose: () => void; onDone: () => void }) {
    const fields = props.fields.filter((field) => !(field.onlyNew && editing));
    const [values, setValues] = useState<Json>(() =>
        Object.fromEntries(
            fields.map((field) => [
                field.name,
                editing?.[field.name] ??
                    field.initial ??
                    (field.kind === 'checkbox' ? false : field.kind === 'checks' ? [] : ''),
            ]),
        ),
    );
    const [custom, setCustom] = useState<Json>(() => editing?.fields ?? {});
    const { run, busy } = useAction();
    const set = (name: string, value: Json) => setValues((current: Json) => ({ ...current, [name]: value }));

    const save = () =>
        run(async () => {
            const cleaned = Object.fromEntries(
                Object.entries(values).map(([name, value]) => [name, value === '' ? null : value]),
            );
            if (definitions.length > 0) {
                cleaned.fields = custom;
            }

            const body = props.toBody ? props.toBody(cleaned, editing) : cleaned;
            const response = editing
                ? await api('PUT', `${props.path}/${editing[props.idKey]}`, body)
                : await api('POST', props.path, body);

            props.onSaved?.(response, editing);
            onDone();
        }, 'Saved.');

    return (
        <Modal title={editing ? `Edit ${props.title.toLowerCase()}` : (props.newLabel ?? 'Add new')} onClose={onClose}>
            {fields.map((field) => (
                <FormInput
                    key={field.name}
                    field={field}
                    value={values[field.name]}
                    onChange={(value) => set(field.name, value)}
                />
            ))}
            {definitions.length > 0 && <FieldSet fields={definitions} values={custom} onChange={setCustom} />}
            <div className="flex justify-end gap-2">
                <Button onClick={onClose}>Cancel</Button>
                <Button variant="primary" disabled={busy} onClick={() => void save()}>
                    Save
                </Button>
            </div>
        </Modal>
    );
}

export function FormInput({
    field,
    value,
    onChange,
}: {
    field: FormField;
    value: Json;
    onChange: (value: Json) => void;
}) {
    if (field.kind === 'checkbox') {
        return <Checkbox label={field.label} checked={Boolean(value)} onChange={onChange} />;
    }

    let input: ReactNode;

    if (field.kind === 'textarea') {
        input = <Textarea value={value ?? ''} onChange={(event) => onChange(event.target.value)} />;
    } else if (field.kind === 'select') {
        input = (
            <Select value={value ?? ''} onChange={(value) => onChange(value)}>
                <option value="">Choose…</option>
                {field.options?.map((option) => (
                    <option key={option.value} value={option.value}>
                        {option.label}
                    </option>
                ))}
            </Select>
        );
    } else if (field.kind === 'checks') {
        const chosen: string[] = Array.isArray(value) ? value : [];

        input = (
            <div className="grid gap-2 sm:grid-cols-2">
                {field.options?.map((option) => (
                    <Checkbox
                        key={option.value}
                        label={option.label}
                        checked={chosen.includes(option.value)}
                        onChange={(on) =>
                            onChange(on ? [...chosen, option.value] : chosen.filter((item) => item !== option.value))
                        }
                    />
                ))}
            </div>
        );
    } else {
        input = (
            <Input
                type={field.kind ?? 'text'}
                value={value ?? ''}
                autoComplete={field.kind === 'password' ? 'new-password' : undefined}
                onChange={(event) =>
                    onChange(
                        field.kind === 'number' && event.target.value !== ''
                            ? Number(event.target.value)
                            : event.target.value,
                    )
                }
            />
        );
    }

    return (
        <Labeled label={field.label} hint={field.hint} required={field.required}>
            {input}
        </Labeled>
    );
}
