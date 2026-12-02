import { useNavigate } from "@tanstack/react-router";

import { errorMessage } from "@/api/client";
import { LoginForm } from "@/components/LoginForm";
import { afterLoginTarget, useLogin } from "@/lib/auth";

/** Halaman /login: form + mutasi login + arah sesuai peran atau `?next=`. */
export function LoginPage({ next }: { next?: string }) {
  const navigate = useNavigate();
  const login = useLogin();

  return (
    <LoginForm
      pending={login.isPending}
      error={login.isError ? errorMessage(login.error) : undefined}
      onSubmit={(values) =>
        login.mutate(values, {
          onSuccess: (me) => {
            void navigate({ to: afterLoginTarget(me.role, next), replace: true });
          },
        })
      }
    />
  );
}
