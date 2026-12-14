import { KeyRound, Plug, Trash2 } from "lucide-react";
import { useState } from "react";

import {
  errorMessage,
  type AiConfigResponse,
  type AiProvider,
  type AiTestRequest,
  type AiTestResponse,
  type SaveAiConfigRequest,
} from "@/api/client";
import { Banner } from "@/components/ui/banner";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { NumberField } from "@/components/ui/number-field";
import { PasswordField } from "@/components/ui/password-field";
import { Select } from "@/components/ui/select";
import { TextField } from "@/components/ui/text-field";
import {
  CONSENT_TEXT,
  FIGURES_HELP,
  FIGURES_LABEL,
  PROVIDER_LABELS,
  PROVIDER_OPTIONS,
  formatDateTime,
  millionsToTokens,
  priceNote,
  tokensToMillions,
} from "@/lib/admin/ai";
import { fieldErrors } from "@/lib/admin/errors";

import { ChangeKeyDialog } from "./ChangeKeyDialog";

export interface AiConfigFormProps {
  config: AiConfigResponse;
  /** Melempar `ApiError` bila uji gagal. */
  onTest: (body: AiTestRequest) => Promise<AiTestResponse>;
  onSave: (body: SaveAiConfigRequest) => Promise<void>;
  onDelete: () => Promise<void>;
}

type TestState =
  | { status: "idle" }
  | { status: "testing" }
  | {
      status: "ok";
      /** Penyedia, endpoint, dan key yang diuji; berubah = uji batal. */
      signature: string;
      models: string[] | null;
      probedModel: string | null;
      testedAt: string;
    }
  | { status: "error"; signature: string; message: string };

const CARD = "flex flex-col gap-4 rounded-lg bg-surface p-4 shadow-card sm:p-6";
const CARD_TITLE = "text-lg font-semibold text-text";

function isProvider(value: string): value is AiProvider {
  return value in PROVIDER_LABELS;
}

/**
 * Form konfigurasi Asisten AI (FR-76–FR-83, docs/DESIGN_SYSTEM.md 5.4):
 * Koneksi, Model, Batas pemakaian, Persetujuan, simpan, dan Hapus konfigurasi.
 *
 * Aturan utama (FR-80): penyedia, endpoint, key, dan model hanya bisa disimpan
 * setelah uji koneksi berhasil dengan isian yang sama; mengubah salah satunya
 * membatalkan hasil uji. Server menegakkan aturan yang sama (`AI_NOT_VERIFIED`).
 * Batas dan izin gambar soal (S20) boleh disimpan tanpa uji ulang. API key tidak pernah diisi dari
 * server: yang tampil hanya bentuk tersamarnya. Harga tidak diisi super admin:
 * perkiraan biaya memakai tabel harga bawaan aplikasi, dan batas token bulanan
 * diisi dalam juta token (1 = 1.000.000).
 */
export function AiConfigForm({ config, onTest, onSave, onDelete }: AiConfigFormProps) {
  const savedProvider = config.provider ?? null;
  const configured = savedProvider !== null;
  const locked = !config.secret_key_configured;

  const [provider, setProvider] = useState<AiProvider | null>(savedProvider);
  const [baseUrl, setBaseUrl] = useState(config.base_url ?? "");
  const [apiKey, setApiKey] = useState("");
  const [model, setModel] = useState(config.model ?? "");
  const [dailyLimit, setDailyLimit] = useState<number | null>(config.daily_limit);
  const [questionLimit, setQuestionLimit] = useState<number | null>(
    config.max_questions_per_request,
  );
  /** In millions of tokens, as typed; the API takes plain tokens. */
  const [monthlyLimit, setMonthlyLimit] = useState<number | null>(
    tokensToMillions(config.monthly_token_limit),
  );
  const [figuresEnabled, setFiguresEnabled] = useState(config.figures_enabled);
  const [consent, setConsent] = useState(false);
  const [test, setTest] = useState<TestState>({ status: "idle" });
  const [errors, setErrors] = useState<Record<string, string>>({});
  const [saveError, setSaveError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [pendingProvider, setPendingProvider] = useState<AiProvider | null>(null);
  const [changingKey, setChangingKey] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [deleteBusy, setDeleteBusy] = useState(false);

  const sameProvider = configured && provider === savedProvider;
  const isCustom = provider === "custom";
  const endpoint = baseUrl.trim();
  const modelName = model.trim();
  const signature = `${provider ?? ""}|${isCustom ? endpoint : ""}|${apiKey.trim()}`;
  const sameEndpoint = sameProvider && (isCustom ? endpoint === (config.base_url ?? "") : true);
  /** Koneksi tersimpan tidak disentuh: boleh simpan batas tanpa uji. */
  const connectionUnchanged =
    sameEndpoint && apiKey.trim() === "" && modelName === (config.model ?? "");

  const tested = test.status === "ok" && test.signature === signature ? test : null;
  // The model is typed by hand for Custom, and for any provider whose test
  // came back without a model list.
  const manualModel = isCustom || (tested !== null && tested.models === null);
  // Endpoint Custom hanya terverifikasi lewat panggilan uji dengan modelnya.
  const testCoversModel =
    tested !== null &&
    modelName !== "" &&
    (tested.probedModel === modelName || (!isCustom && (tested.models ?? []).includes(modelName)));
  const testError = test.status === "error" && test.signature === signature ? test.message : null;

  const monthlyTokens = millionsToTokens(monthlyLimit);
  const settingsDirty =
    dailyLimit !== config.daily_limit ||
    questionLimit !== config.max_questions_per_request ||
    figuresEnabled !== config.figures_enabled ||
    monthlyTokens !== (config.monthly_token_limit ?? null);
  const needsConsent = !sameProvider;
  const canSave =
    !locked &&
    !saving &&
    provider !== null &&
    dailyLimit !== null &&
    questionLimit !== null &&
    (connectionUnchanged ? settingsDirty : testCoversModel && (!needsConsent || consent));
  const canTest =
    !locked &&
    provider !== null &&
    test.status !== "testing" &&
    (apiKey.trim() !== "" || sameEndpoint) &&
    (!isCustom || endpoint !== "");

  const saveLabel = needsConsent ? "Simpan dan aktifkan" : "Simpan perubahan";
  const saveBlockedReason =
    canSave || locked || provider === null || connectionUnchanged
      ? null
      : !testCoversModel
        ? needsConsent
          ? "Uji koneksi dan centang persetujuan untuk mengaktifkan."
          : "Konfigurasi baru bisa disimpan setelah uji koneksi berhasil."
        : "Centang persetujuan untuk mengaktifkan.";

  const modelOptions = (() => {
    const listed = tested?.models ?? [];
    const names = sameEndpoint && config.model ? [config.model, ...listed] : listed;
    return [...new Set(names)].map((name) => ({ value: name, label: name }));
  })();

  const resetTo = (next: AiProvider | null) => {
    const back = next !== null && next === savedProvider;
    setProvider(next);
    setBaseUrl(back ? (config.base_url ?? "") : "");
    setApiKey("");
    setModel(back ? (config.model ?? "") : "");
    setConsent(false);
    setTest({ status: "idle" });
    setErrors({});
    setSaveError(null);
  };

  const resetAll = () => {
    resetTo(savedProvider);
    setDailyLimit(config.daily_limit);
    setQuestionLimit(config.max_questions_per_request);
    setMonthlyLimit(tokensToMillions(config.monthly_token_limit));
    setFiguresEnabled(config.figures_enabled);
  };

  const chooseProvider = (value: string) => {
    if (!isProvider(value) || value === provider) return;
    // Mengganti penyedia yang sudah tersimpan menghapus key dan persetujuan.
    if (configured && provider === savedProvider) setPendingProvider(value);
    else resetTo(value);
  };

  const runTest = async () => {
    if (provider === null) return;
    const tried = signature;
    const probed = manualModel && modelName !== "" ? modelName : null;
    setTest({ status: "testing" });
    setErrors({});
    setSaveError(null);
    try {
      const result = await onTest({
        provider,
        base_url: isCustom ? endpoint : undefined,
        api_key: apiKey.trim() || undefined,
        model: probed ?? undefined,
      });
      setTest({
        status: "ok",
        signature: tried,
        models: result.models ?? null,
        probedModel: result.model_verified ? probed : null,
        testedAt: result.tested_at,
      });
    } catch (err) {
      const fields = fieldErrors(err);
      setErrors(fields);
      setTest(
        Object.keys(fields).length > 0
          ? { status: "idle" }
          : { status: "error", signature: tried, message: errorMessage(err) },
      );
    }
  };

  const save = async () => {
    if (provider === null) return;
    setSaving(true);
    setErrors({});
    setSaveError(null);
    try {
      await onSave({
        provider,
        base_url: isCustom ? endpoint : undefined,
        model: modelName,
        api_key: apiKey.trim() || undefined,
        daily_limit: dailyLimit ?? 0,
        max_questions_per_request: questionLimit ?? 0,
        monthly_token_limit: monthlyTokens,
        figures_enabled: figuresEnabled,
        consent: needsConsent ? consent : undefined,
      });
    } catch (err) {
      const fields = fieldErrors(err);
      setErrors(fields);
      if (Object.keys(fields).length === 0) setSaveError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  };

  /** Ganti API key: uji key baru dengan koneksi tersimpan, lalu simpan. */
  const replaceKey = async (newKey: string) => {
    if (savedProvider === null) return;
    const base_url = config.base_url ?? undefined;
    const savedModel = config.model ?? "";
    await onTest({
      provider: savedProvider,
      base_url,
      api_key: newKey,
      model: savedProvider === "custom" ? savedModel : undefined,
    });
    await onSave({
      provider: savedProvider,
      base_url,
      model: savedModel,
      api_key: newKey,
      daily_limit: config.daily_limit,
      max_questions_per_request: config.max_questions_per_request,
      monthly_token_limit: config.monthly_token_limit ?? null,
    });
  };

  const fieldsDisabled = locked || provider === null;
  // The server only knows the price of the saved model; a model picked but
  // not saved yet gets its note after saving.
  const savedModelShown = sameEndpoint && modelName !== "" && modelName === (config.model ?? "");

  return (
    <form
      className="flex flex-col gap-6"
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        if (canSave) void save();
      }}
    >
      <section aria-labelledby="ai-connection-title" className={CARD}>
        <h2 id="ai-connection-title" className={CARD_TITLE}>
          Koneksi
        </h2>
        <Select
          id="ai-provider"
          label="Penyedia AI"
          value={provider ?? undefined}
          onValueChange={chooseProvider}
          options={PROVIDER_OPTIONS}
          placeholder="Pilih penyedia"
          disabled={locked}
          hint={
            configured
              ? "Mengganti penyedia menghapus key dan persetujuan yang tersimpan."
              : undefined
          }
        />
        {isCustom ? (
          <TextField
            id="ai-base-url"
            label="Alamat endpoint"
            value={baseUrl}
            onChange={(e) => setBaseUrl(e.target.value)}
            error={errors.base_url}
            hint="Isi alamat endpoint yang kompatibel dengan OpenAI, misalnya https://ai.contoh.com/v1."
            disabled={locked}
            inputMode="url"
            autoComplete="off"
            spellCheck={false}
            className="font-mono"
          />
        ) : null}
        {/* A changed endpoint is a new connection: the saved key is never
            reused for it, so the key has to be typed again. */}
        {sameEndpoint ? (
          <div className="flex flex-col gap-1">
            <span className="text-sm font-medium text-text">API key</span>
            <div className="flex flex-wrap items-center justify-between gap-2 rounded-md border border-border bg-surface-muted px-3 py-2">
              <span className="flex min-w-0 items-center gap-2 text-sm text-text-muted">
                <KeyRound className="size-4 shrink-0" aria-hidden="true" />
                <span className="font-mono text-text">{config.api_key_hint}</span>
                disimpan terenkripsi
              </span>
              <Button
                type="button"
                variant="secondary"
                size="sm"
                disabled={locked}
                onClick={() => setChangingKey(true)}
              >
                Ganti API key
              </Button>
            </div>
            <p className="text-sm text-text-muted">
              Key tidak bisa dilihat lagi. Mengganti key berarti mengisi ulang seluruh key, lalu uji
              koneksi.
            </p>
          </div>
        ) : (
          <PasswordField
            id="ai-key"
            label="API key"
            value={apiKey}
            onChange={(e) => setApiKey(e.target.value)}
            error={errors.api_key}
            disabled={fieldsDisabled}
            autoComplete="off"
            spellCheck={false}
          />
        )}
        <div className="flex flex-wrap items-center gap-3">
          <Button
            type="button"
            variant="secondary"
            loading={test.status === "testing"}
            disabled={!canTest}
            onClick={() => void runTest()}
          >
            <Plug aria-hidden="true" />
            Uji koneksi
          </Button>
          <span className="text-sm text-text-muted">
            {tested
              ? `Terakhir berhasil ${formatDateTime(tested.testedAt)}`
              : sameProvider && config.verified_at
                ? `Terakhir berhasil ${formatDateTime(config.verified_at)}`
                : "Konfigurasi baru bisa disimpan setelah uji koneksi berhasil."}
          </span>
        </div>
        {testError ? <Banner variant="danger">{testError}</Banner> : null}
        {tested && manualModel && tested.probedModel === null ? (
          <Banner variant="info">
            Penyedia ini tidak memberikan daftar model. Ketik nama model, lalu uji koneksi lagi.
          </Banner>
        ) : null}
        {tested && (!manualModel || tested.probedModel !== null) ? (
          <Banner variant="success">Terhubung. Pilih model yang akan dipakai guru.</Banner>
        ) : null}
      </section>

      <section aria-labelledby="ai-model-title" className={CARD}>
        <h2 id="ai-model-title" className={CARD_TITLE}>
          Model
        </h2>
        {manualModel ? (
          <TextField
            id="ai-model"
            label="Model"
            value={model}
            onChange={(e) => setModel(e.target.value)}
            error={errors.model}
            hint="Nama model persis seperti di dokumentasi penyedia. Setelah mengetik, uji koneksi lagi."
            disabled={fieldsDisabled}
            autoComplete="off"
            spellCheck={false}
            className="font-mono"
          />
        ) : (
          <Select
            id="ai-model"
            label="Model"
            value={modelName === "" ? undefined : modelName}
            onValueChange={setModel}
            options={modelOptions}
            placeholder="Pilih model"
            error={errors.model}
            hint="Mengganti model wajib uji koneksi ulang."
            disabled={fieldsDisabled || modelOptions.length === 0}
          />
        )}
        {savedModelShown ? (
          <p id="ai-price-note" className="text-sm text-text-muted">
            {priceNote(config)}
          </p>
        ) : null}
      </section>

      <section aria-labelledby="ai-limit-title" className={CARD}>
        <h2 id="ai-limit-title" className={CARD_TITLE}>
          Batas pemakaian
        </h2>
        <NumberField
          id="ai-daily-limit"
          label="Batas buat soal per guru per hari"
          value={dailyLimit}
          onChange={setDailyLimit}
          error={errors.daily_limit}
          hint="1 sampai 50. Hari dihitung menurut zona waktu sekolah dan perubahan berlaku segera. Permintaan yang gagal tidak memotong jatah guru."
          unit="kali per hari"
          min={1}
          max={50}
          step={1}
          disabled={fieldsDisabled}
        />
        <NumberField
          id="ai-question-limit"
          label="Batas jumlah soal sekali buat"
          value={questionLimit}
          onChange={setQuestionLimit}
          error={errors.max_questions_per_request}
          hint="1 sampai 50. Berlaku untuk setiap permintaan guru dan perubahan berlaku segera. Makin banyak soal, makin lama guru menunggu dan makin banyak token terpakai."
          unit="soal"
          min={1}
          max={50}
          step={1}
          disabled={fieldsDisabled}
        />
        <NumberField
          id="ai-monthly-limit"
          label="Batas token per bulan (opsional)"
          value={monthlyLimit}
          onChange={setMonthlyLimit}
          error={errors.monthly_token_limit}
          hint="Dalam juta token: isi 1 untuk 1 juta token. Kosongkan bila tanpa batas. Token masuk dan keluar semua guru dijumlah per bulan kalender."
          unit="juta token"
          min={0}
          step="any"
          disabled={fieldsDisabled}
        />
        <div className="flex flex-col gap-1">
          <label
            htmlFor="ai-figures"
            className="flex items-start gap-3 text-sm font-medium text-text"
          >
            <input
              id="ai-figures"
              type="checkbox"
              className="mt-0.5 size-5 shrink-0 accent-primary-600"
              checked={figuresEnabled}
              disabled={fieldsDisabled}
              aria-describedby="ai-figures-help"
              onChange={(e) => setFiguresEnabled(e.target.checked)}
            />
            <span>{FIGURES_LABEL}</span>
          </label>
          <p id="ai-figures-help" className="pl-8 text-sm text-text-muted">
            {FIGURES_HELP}
          </p>
        </div>
      </section>

      <section aria-labelledby="ai-consent-title" className={CARD}>
        <h2 id="ai-consent-title" className={CARD_TITLE}>
          Persetujuan pengiriman data
        </h2>
        <label htmlFor="ai-consent" className="flex items-start gap-3 text-sm text-text">
          <input
            id="ai-consent"
            type="checkbox"
            className="mt-0.5 size-5 shrink-0 accent-primary-600"
            checked={sameProvider || consent}
            disabled={fieldsDisabled || sameProvider}
            aria-invalid={errors.consent ? true : undefined}
            aria-describedby={errors.consent ? "ai-consent-error" : undefined}
            onChange={(e) => setConsent(e.target.checked)}
          />
          <span>{CONSENT_TEXT}</span>
        </label>
        {errors.consent ? (
          <p id="ai-consent-error" role="alert" className="text-sm text-danger-600">
            {errors.consent}
          </p>
        ) : null}
        {sameProvider && config.consented_at && savedProvider ? (
          <p className="text-sm text-text-muted">
            Disetujui {config.consented_by_name ?? "super admin"} pada{" "}
            {formatDateTime(config.consented_at)} untuk penyedia {PROVIDER_LABELS[savedProvider]}.
            Tercatat di audit log.
          </p>
        ) : null}
      </section>

      {saveError ? <Banner variant="danger">{saveError}</Banner> : null}
      <div className="flex flex-col items-stretch gap-2 sm:items-end">
        {saveBlockedReason ? (
          <p id="ai-save-reason" className="text-sm text-text-muted">
            {saveBlockedReason}
          </p>
        ) : null}
        <div className="flex justify-end gap-2">
          <Button
            type="button"
            variant="secondary"
            disabled={saving || test.status === "testing"}
            onClick={resetAll}
          >
            Batal
          </Button>
          <Button
            type="submit"
            loading={saving}
            disabled={!canSave}
            aria-describedby={saveBlockedReason ? "ai-save-reason" : undefined}
          >
            {saveLabel}
          </Button>
        </div>
      </div>

      {configured ? (
        <section aria-labelledby="ai-delete-title" className={CARD}>
          <h2 id="ai-delete-title" className={CARD_TITLE}>
            Hapus konfigurasi
          </h2>
          <p className="text-sm text-text-muted">
            Menghapus penyedia, model, key terenkripsi, persetujuan, dan batas pemakaian. Catatan
            pemakaian tetap tersimpan.
          </p>
          <div>
            <Button type="button" variant="danger" onClick={() => setDeleting(true)}>
              <Trash2 aria-hidden="true" />
              Hapus konfigurasi
            </Button>
          </div>
        </section>
      ) : null}

      <ConfirmDialog
        open={pendingProvider !== null}
        onOpenChange={(open) => {
          if (!open) setPendingProvider(null);
        }}
        title="Ganti penyedia AI?"
        description={`Konfigurasi ${savedProvider ? PROVIDER_LABELS[savedProvider] : ""} akan dihapus dan perlu persetujuan ulang.`}
        confirmLabel="Ganti penyedia"
        onConfirm={() => {
          resetTo(pendingProvider);
          setPendingProvider(null);
        }}
      />
      <ConfirmDialog
        open={deleting}
        onOpenChange={setDeleting}
        title="Hapus konfigurasi AI?"
        description="Penyedia, model, key, dan persetujuan dihapus. Opsi Buat soal dengan AI hilang dari editor soal semua guru. Catatan pemakaian tetap tersimpan."
        confirmLabel="Hapus konfigurasi"
        destructive
        role="alertdialog"
        processing={deleteBusy}
        onConfirm={() => {
          setDeleteBusy(true);
          void onDelete()
            .then(() => setDeleting(false))
            .catch((err: unknown) => {
              // Close first: the banner sits behind the dialog overlay.
              setDeleting(false);
              setSaveError(errorMessage(err));
            })
            .finally(() => setDeleteBusy(false));
        }}
      />
      <ChangeKeyDialog open={changingKey} onOpenChange={setChangingKey} onSubmit={replaceKey} />
    </form>
  );
}
