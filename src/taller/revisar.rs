//! Lo que une los chats con la ventana de cambios: qué chats hay en su carpeta, mandarles lo que ha comentado la persona
//! y enseñar lo último que ha hecho uno.

use std::cmp::Reverse;
use std::path::Path;

use gpui_kit::*;

use super::{Donde, Puesto, Taller, Vivo};
use crate::cambios::{Cambios, Chat};
use crate::conversacion::Recado;
use crate::copias::Copias;
use crate::guardado::Gusto;
use crate::ias::Ia;
use crate::lanzador::cobro_de;

impl Taller {
    /// Los chats de esa carpeta, el último con el que se ha hablado delante.
    fn chats_de(&self, carpeta: &Path, cx: &App) -> Vec<Chat> {
        let mut suyos: Vec<_> =
            self.memoria.hilos.iter().filter(|hilo| hilo.ia.conversa() && hilo.proyecto == carpeta).collect();
        suyos.sort_by_key(|hilo| Reverse(hilo.cuando));
        let chat = |id, ia| Chat { hilo: id, ia, titulo: self.titulo(id, cx), trabaja: self.ocupado(id, cx) };
        suyos.into_iter().map(|hilo| chat(hilo.id, hilo.ia)).collect()
    }

    /// Con la que se empieza un chat nuevo: la que se elige siempre.
    fn la_de_siempre(&self) -> Ia {
        self.memoria.preferidas.iter().copied().find(|ia| ia.conversa()).unwrap_or(Ia::Claude)
    }

    pub(super) fn dice_los_chats(&self, cambios: &Entity<Cambios>, cx: &mut Context<Self>) {
        let chats = self.chats_de(&cambios.read(cx).proyecto, cx);
        let nuevo = self.la_de_siempre();
        let dicho = self.con_quien(nuevo, Some(&cambios.read(cx).proyecto), cx);
        cambios.update(cx, |cambios, cx| cambios.pon_chats(chats, nuevo, dicho, cx));
    }

    /// Con quién iría un chat nuevo de esa IA y, si se paga por uso, que se vea.
    pub(super) fn con_quien(&self, ia: Ia, carpeta: Option<&Path>, cx: &App) -> String {
        cobro_de(&Gusto::de(ia, &self.memoria.gustos), carpeta, cx).con_quien(ia)
    }

    /// Los comentarios van al chat elegido, o a uno nuevo. Si no salen, siguen donde estaban y se dice por qué.
    pub(super) fn manda_lo_comentado(
        &mut self,
        cambios: &Entity<Cambios>,
        hilo: Option<u64>,
        recado: &str,
        numeros: &[u64],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let nuevo = hilo.is_none();
        let id = hilo.unwrap_or_else(|| {
            let gusto = Gusto::de(self.la_de_siempre(), &self.memoria.gustos);
            let carpeta = cambios.read(cx).proyecto.clone();
            self.apunta(gusto, carpeta, self.memoria.modo.clone())
        });
        let recado = Recado { texto: recado.to_string(), adjuntos: vec![] };
        let charla = match self.despierta(id, window, cx).then(|| self.vivos.get(&id)) {
            Some(Some(Vivo::Charla(charla))) => Some(charla.clone()),
            _ => None,
        };
        let mandado = match charla {
            Some(charla) => charla.update(cx, |charla, cx| charla.recibe_comentarios(recado, cx)),
            None => Err("Ese chat ya no está. Elige otro."),
        };
        match mandado {
            Ok(()) => {
                cambios.update(cx, |cambios, cx| cambios.se_han_mandado(numeros, cx));
                if nuevo {
                    self.pone(Puesto::Hilo(id), Donde::AlLado, window, cx);
                } else {
                    self.abre_hilo(id, false, window, cx);
                }
            }
            Err(porque) => {
                if nuevo {
                    self.memoria.hilos.retain(|hilo| hilo.id != id);
                }
                cambios.update(cx, |cambios, cx| cambios.no_se_han_mandado(porque, cx));
            }
        }
    }

    /// Lo último que ha hecho ese chat. Si trabaja en una copia, lo que hay en ella.
    pub(super) fn ensena_lo_ultimo(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(carpeta) = self.guardado(id).map(|hilo| hilo.proyecto.clone()) else { return };
        if let Some((encargo, raiz)) = Copias::de(&carpeta, cx).map(|copia| (copia.encargo, copia.raiz.clone())) {
            return self.compara(encargo, Some(&raiz), window, cx);
        }
        let cambios = self.los_cambios_de(carpeta, window, cx);
        cambios.update(cx, |cambios, cx| cambios.mira_lo_ultimo(id, cx));
    }
}
