/** A loosely typed JSON value, as the management API returns it. */
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export type Json = any;

export class ApiError extends Error {
    status: number;
    errors: Record<string, string[]>;

    constructor(status: number, message: string, errors: Record<string, string[]> = {}) {
        super(message);
        this.status = status;
        this.errors = errors;
    }
}

function csrfToken(): string {
    const match = /(?:^|; )XSRF-TOKEN=([^;]+)/.exec(document.cookie);

    return match ? decodeURIComponent(match[1]) : '';
}

export async function api(method: string, path: string, body?: unknown): Promise<Json> {
    const isForm = body instanceof FormData;
    const headers: Record<string, string> = { Accept: 'application/json', 'X-XSRF-TOKEN': csrfToken() };

    if (body !== undefined && !isForm) {
        headers['Content-Type'] = 'application/json';
    }

    const response = await fetch(`/admin/api${path}`, {
        method,
        headers,
        credentials: 'same-origin',
        body: body === undefined ? undefined : isForm ? body : JSON.stringify(body),
    });

    if (response.status === 401) {
        window.location.assign('/admin/login');
    }

    const payload: Json = response.status === 204 ? null : await response.json().catch(() => null);

    if (!response.ok) {
        throw new ApiError(response.status, payload?.message ?? `Request failed (${response.status})`, payload?.errors);
    }

    return payload;
}

export function errorMessage(error: unknown): string {
    if (error instanceof ApiError) {
        const details = Object.entries(error.errors ?? {}).map(
            ([field, messages]) => `${field}: ${messages.join(' ')}`,
        );

        return details.length > 0 ? details.join('\n') : error.message;
    }

    return error instanceof Error ? error.message : 'Something went wrong.';
}

export function query(parameters: Record<string, string | number | undefined | null>): string {
    const search = new URLSearchParams();

    for (const [key, value] of Object.entries(parameters)) {
        if (value !== undefined && value !== null && value !== '') {
            search.set(key, String(value));
        }
    }

    const text = search.toString();

    return text ? `?${text}` : '';
}
