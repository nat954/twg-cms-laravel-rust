import { useEffect, useRef, useState } from 'react';

export interface CaptchaWidget {
    provider: 'none' | 'recaptcha_v2' | 'recaptcha_v3' | 'turnstile' | 'hcaptcha';
    site_key: string | null;
}

interface Renderer {
    render: (element: HTMLElement, options: Record<string, unknown>) => string | number;
    reset: (id?: string | number) => void;
    ready?: (callback: () => void) => void;
    execute?: (siteKey: string, options: { action: string }) => Promise<string>;
}

declare global {
    interface Window {
        grecaptcha?: Renderer;
        turnstile?: Renderer;
        hcaptcha?: Renderer;
    }
}

const scripts: Record<Exclude<CaptchaWidget['provider'], 'none'>, (siteKey: string) => string> = {
    recaptcha_v2: () => 'https://www.google.com/recaptcha/api.js?render=explicit',
    recaptcha_v3: (siteKey) => `https://www.google.com/recaptcha/api.js?render=${encodeURIComponent(siteKey)}`,
    turnstile: () => 'https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit',
    hcaptcha: () => 'https://js.hcaptcha.com/1/api.js?render=explicit',
};

function renderer(provider: CaptchaWidget['provider']): Renderer | undefined {
    if (provider === 'turnstile') {
        return window.turnstile;
    }

    return provider === 'hcaptcha' ? window.hcaptcha : window.grecaptcha;
}

function load(src: string): Promise<void> {
    const existing = document.querySelector<HTMLScriptElement>(`script[src="${src}"]`);
    if (existing?.dataset.loaded) {
        return Promise.resolve();
    }

    return new Promise((resolve, reject) => {
        const script = existing ?? document.createElement('script');
        script.addEventListener('load', () => {
            script.dataset.loaded = 'true';
            resolve();
        });
        script.addEventListener('error', () => reject(new Error(`Could not load ${src}`)));

        if (!existing) {
            script.src = src;
            script.async = true;
            document.head.appendChild(script);
        }
    });
}

/**
 * Draws the site's captcha and keeps a fresh token in a hidden `captcha_token` input.
 * Tokens work once, so it fetches a new one each time `attempt` changes.
 */
export function Captcha({
    widget,
    attempt,
    action = 'login',
}: {
    widget: CaptchaWidget;
    attempt: number;
    action?: string;
}) {
    const box = useRef<HTMLDivElement>(null);
    const rendered = useRef<string | number | null>(null);
    const [token, setToken] = useState('');
    const [failed, setFailed] = useState(false);
    const { provider, site_key: siteKey } = widget;

    useEffect(() => {
        if (provider === 'none' || !siteKey) {
            return;
        }

        let cancelled = false;
        let refresh: number | undefined;

        const draw = () => {
            const api = renderer(provider);
            if (cancelled || !api) {
                return;
            }

            if (provider === 'recaptcha_v3') {
                const execute = () =>
                    void api.execute?.(siteKey, { action }).then((fresh) => !cancelled && setToken(fresh));
                execute();
                refresh = window.setInterval(execute, 90_000);

                return;
            }

            if (box.current && rendered.current === null) {
                rendered.current = api.render(box.current, {
                    sitekey: siteKey,
                    callback: setToken,
                    'expired-callback': () => setToken(''),
                    'error-callback': () => setToken(''),
                });
            }
        };

        load(scripts[provider](siteKey))
            .then(() => {
                const api = renderer(provider);
                if (api?.ready) {
                    api.ready(draw);
                } else {
                    draw();
                }
            })
            .catch(() => setFailed(true));

        return () => {
            cancelled = true;
            window.clearInterval(refresh);
        };
    }, [provider, siteKey, action]);

    useEffect(() => {
        if (attempt === 0 || provider === 'none' || !siteKey) {
            return;
        }

        const api = renderer(provider);
        setToken('');

        if (provider === 'recaptcha_v3') {
            void api?.execute?.(siteKey, { action }).then(setToken);
        } else if (rendered.current !== null) {
            api?.reset(rendered.current);
        }
    }, [attempt, provider, siteKey, action]);

    if (provider === 'none' || !siteKey) {
        return null;
    }

    return (
        <div className="flex flex-col gap-1">
            <input type="hidden" name="captcha_token" value={token} />
            {provider !== 'recaptcha_v3' && <div ref={box} className="min-h-[65px]" />}
            {provider === 'recaptcha_v3' && (
                <p className="text-[11px] leading-snug text-zinc-400">
                    Protected by reCAPTCHA. The Google{' '}
                    <a className="underline" href="https://policies.google.com/privacy">
                        Privacy Policy
                    </a>{' '}
                    and{' '}
                    <a className="underline" href="https://policies.google.com/terms">
                        Terms of Service
                    </a>{' '}
                    apply.
                </p>
            )}
            {failed && (
                <span className="text-xs text-red-700">
                    The captcha could not load. Check your connection and reload.
                </span>
            )}
        </div>
    );
}
