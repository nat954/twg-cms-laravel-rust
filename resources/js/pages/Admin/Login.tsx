import { Form, Head, usePage } from '@inertiajs/react';

export default function Login() {
    const { name } = usePage<{ name: string }>().props;

    return (
        <div className="flex min-h-screen items-center justify-center bg-zinc-100 p-6">
            <Head title="Sign in" />
            <div className="w-full max-w-sm rounded-xl border border-zinc-200 bg-white p-8 shadow-sm">
                <h1 className="text-lg font-semibold text-zinc-900">{name}</h1>
                <p className="mt-1 text-sm text-zinc-500">Sign in to manage your site.</p>

                <Form
                    action="/admin/login"
                    method="post"
                    resetOnError={['password']}
                    className="mt-6 flex flex-col gap-4"
                >
                    {({ errors, processing }) => (
                        <>
                            <label className="flex flex-col gap-1.5 text-sm font-medium text-zinc-800">
                                Email
                                <input
                                    type="email"
                                    name="email"
                                    autoComplete="username"
                                    autoFocus
                                    required
                                    className="rounded-md border border-zinc-300 px-3 py-2 text-sm font-normal outline-none focus:border-emerald-600 focus:ring-2 focus:ring-emerald-600/20"
                                />
                                {errors.email && (
                                    <span className="text-xs font-normal text-red-700">{errors.email}</span>
                                )}
                            </label>
                            <label className="flex flex-col gap-1.5 text-sm font-medium text-zinc-800">
                                Password
                                <input
                                    type="password"
                                    name="password"
                                    autoComplete="current-password"
                                    required
                                    className="rounded-md border border-zinc-300 px-3 py-2 text-sm font-normal outline-none focus:border-emerald-600 focus:ring-2 focus:ring-emerald-600/20"
                                />
                                {errors.password && (
                                    <span className="text-xs font-normal text-red-700">{errors.password}</span>
                                )}
                            </label>
                            <label className="flex items-center gap-2 text-sm text-zinc-700">
                                <input
                                    type="checkbox"
                                    name="remember"
                                    value="true"
                                    className="size-4 accent-emerald-700"
                                />
                                Keep me signed in
                            </label>
                            <button
                                type="submit"
                                disabled={processing}
                                className="rounded-md bg-emerald-700 px-3 py-2 text-sm font-medium text-white hover:bg-emerald-800 disabled:opacity-50"
                            >
                                {processing ? 'Signing in…' : 'Sign in'}
                            </button>
                        </>
                    )}
                </Form>
            </div>
        </div>
    );
}
