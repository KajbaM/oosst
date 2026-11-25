import { useEffect, useState } from 'react';
import { requestJson } from './api';
import { t } from './i18n';

interface About {
  version: string;
  core_version: string;
  library_schema: number;
  license: string;
  repository: string | null;
  third_party_available: boolean;
}

/**
 * About (FR-SET-010, ADR-008): the versions, the licence and the source of
 * this version, so every user of the station can get the source
 * (AGPL-3.0-or-later §13).
 */
export default function AboutSection() {
  const [about, setAbout] = useState<About | null>(null);
  const [error, setError] = useState('');
  useEffect(() => {
    requestJson<About>('/api/v1/about')
      .then(setAbout)
      .catch((reason: unknown) => setError(reason instanceof Error ? reason.message : String(reason)));
  }, []);
  return (
    <section className="diag-section" aria-label={t('about.title')}>
      <header>
        <h2>{t('about.title')}</h2>
      </header>
      {error && (
        <p className="settings-warning" role="alert">
          {t('about.unavailable', { message: error })}
        </p>
      )}
      {about && (
        <dl>
          <dt>{t('about.version')}</dt>
          <dd data-field="version">{about.version}</dd>
          <dt>{t('about.core')}</dt>
          <dd>{about.core_version}</dd>
          <dt>{t('about.librarySchema')}</dt>
          <dd>{about.library_schema}</dd>
          <dt>{t('about.license')}</dt>
          <dd data-field="license">
            <a href="/api/v1/about/license" target="_blank" rel="noreferrer">
              {about.license}
            </a>
          </dd>
          <dt>{t('about.source')}</dt>
          <dd data-field="source">
            {about.repository ? (
              <a href={about.repository} target="_blank" rel="noreferrer">
                {about.repository}
              </a>
            ) : (
              t('about.sourceFromOperator')
            )}
          </dd>
          {about.third_party_available && (
            <>
              <dt>{t('about.thirdParty')}</dt>
              <dd>
                <a href="/api/v1/about/third-party" target="_blank" rel="noreferrer">
                  {t('about.thirdPartyLink')}
                </a>
              </dd>
            </>
          )}
        </dl>
      )}
    </section>
  );
}
