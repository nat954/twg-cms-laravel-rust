import { Form, Head, usePage } from '@inertiajs/react';
import { useState } from 'react';
import { Captcha, type CaptchaWidget } from '../../admin/captcha';

export default function Login() {
    const { name, captcha } = usePage<{ name: string; captcha: CaptchaWidget }>().props;
    const [attempt, setAttempt] = useState(0);

    return (
        <div className="flex min-h-screen items-center justify-center bg-zinc-950 bg-[radial-gradient(ellipse_at_top,var(--color-emerald-900),transparent_60%)] p-6">
            <Head title="Sign in" />
            <div className="animate-pop-in w-full max-w-sm rounded-2xl bg-white p-8 shadow-2xl ring-1 ring-zinc-950/5">
                <span className="flex size-10 items-center justify-center rounded-xl bg-emerald-600 text-base font-bold text-white shadow-sm">
                    {name.charAt(0).toUpperCase()}
                </span>
                <h1 className="mt-5 text-xl font-semibold tracking-tight text-zinc-900">{name}</h1>
                <p className="mt-1 text-sm text-zinc-500">Sign in to manage your site.</p>

                <Form
                    action="/admin/login"
                    method="post"
                    resetOnError={['password']}
                    onFinish={() => setAttempt((count) => count + 1)}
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
                                    className="rounded-lg border border-zinc-300 px-3 py-2 text-sm font-normal shadow-xs transition outline-none hover:border-zinc-400 focus:border-emerald-600 focus:ring-3 focus:ring-emerald-600/15"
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
                                    className="rounded-lg border border-zinc-300 px-3 py-2 text-sm font-normal shadow-xs transition outline-none hover:border-zinc-400 focus:border-emerald-600 focus:ring-3 focus:ring-emerald-600/15"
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
                            <Captcha widget={captcha} attempt={attempt} />
                            {errors.captcha_token && (
                                <span className="-mt-2 text-xs text-red-700">{errors.captcha_token}</span>
                            )}
                            <button
                                type="submit"
                                disabled={processing}
                                className="mt-1 cursor-pointer rounded-lg bg-emerald-700 px-3 py-2.5 text-sm font-medium text-white shadow-xs transition outline-none hover:bg-emerald-800 focus-visible:ring-3 focus-visible:ring-emerald-600/30 disabled:opacity-50"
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
