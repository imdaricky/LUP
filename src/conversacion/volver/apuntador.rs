//! Quien va apuntando cómo estaban los archivos mientras la IA trabaja. Lee y escribe en el disco, así que va aparte y de
//! una cosa en una, en el orden en que pasan.

use std::path::Path;

use gpui_kit::App;
use smol::channel::Sender;

use super::super::Conversacion;
use crate::cambios::Turnos;
use crate::charla::Pieza;
use crate::guardado;
use crate::ias::Habla;
use crate::motor::{ClaseOpcion, ClasePermiso, Permiso, Respuesta, Suceso};
use crate::repo::en_bruto;
use crate::volver::diario::{DelRetrato, Diario, Mirados};

/// Cómo estaba un archivo en el retrato.
fn del_retrato(raiz: &Path, foto: &str, ruta: &Path) -> DelRetrato {
    match busca_en(raiz, foto, ruta) {
        None => DelRetrato::NoConsta,
        Some(None) => DelRetrato::SinClaro,
        Some(Some(bytes)) => DelRetrato::Asi(bytes),
    }
}

/// Nada, si ahí no está. Está y nada, si no se sabe cómo era exactamente.
fn busca_en(raiz: &Path, foto: &str, ruta: &Path) -> Option<Option<Vec<u8>>> {
    let entera = |ruta: &Path| ruta.to_string_lossy().replace('\\', "/");
    let (raiz_entera, ruta) = (format!("{}/", entera(raiz).trim_end_matches('/')), entera(ruta));
    let dentro = ruta.get(..raiz_entera.len()).filter(|suya| suya.to_lowercase() == raiz_entera.to_lowercase());
    let suya = dentro.map(|_| &ruta[raiz_entera.len()..])?;
    let en_git = format!("{foto}:{suya}");
    let guardado = en_bruto(raiz, &["cat-file", "blob", &en_git], b"").ok()?;
    let Ok(en_el_disco) = en_bruto(raiz, &["cat-file", "--filters", &en_git], b"") else { return Some(None) };
    if guardado == en_el_disco {
        return Some(Some(guardado));
    }
    // Con «autocrlf», al sacarlo git le pone los finales de línea de Windows, los tuviera o no. Lo aclara lo que ocupaba la
    // última vez que se guardó. Si ni así se sabe, no se devuelve de cualquier manera.
    let Some(ocupaba) = ocupaba(raiz, suya) else { return Some(None) };
    let en_el_indice = format!(":{suya}");
    let largo = |como| en_bruto(raiz, &["cat-file", como, &en_el_indice], b"").ok().map(|bytes| bytes.len());
    Some(match () {
        _ if largo("blob") == Some(ocupaba) => Some(guardado),
        _ if largo("--filters") == Some(ocupaba) => Some(en_el_disco),
        _ => None,
    })
}

/// Lo que ocupaba en el disco la última vez que git lo miró y estaba como en su índice.
fn ocupaba(raiz: &Path, ruta: &str) -> Option<usize> {
    let dicho = en_bruto(raiz, &["--literal-pathspecs", "ls-files", "--debug", "--", ruta], b"").ok()?;
    let dicho = String::from_utf8_lossy(&dicho).into_owned();
    dicho.lines().find_map(|linea| linea.trim().strip_prefix("size: ")?.split_whitespace().next()?.parse().ok())
}

type Encargo = Box<dyn FnOnce(&mut Diario) + Send>;

pub struct Apuntador(Sender<Encargo>);

impl Apuntador {
    fn nuevo(hilo: u64, cx: &App) -> Self {
        let (manda, llegan) = smol::channel::unbounded::<Encargo>();
        cx.background_executor()
            .spawn(async move {
                let mut diario = None;
                while let Ok(encargo) = llegan.recv().await {
                    encargo(diario.get_or_insert_with(|| Diario::abre(&guardado::sitio(), hilo)));
                }
            })
            .detach();
        Self(manda)
    }

    pub fn haz(&self, encargo: impl FnOnce(&mut Diario) + Send + 'static) {
        self.0.try_send(Box::new(encargo)).ok();
    }
}

impl Conversacion {
    /// Claude guarda él cómo estaban los archivos.
    pub(in crate::conversacion) fn lleva_diario(&self) -> bool {
        self.hilo.ia.ficha().habla != Habla::Claude
    }

    pub(in crate::conversacion) fn apuntador(&mut self, cx: &App) -> &Apuntador {
        let hilo = self.hilo.id;
        self.apuntador.get_or_insert_with(|| Apuntador::nuevo(hilo, cx))
    }

    /// Se le acaba de mandar un mensaje. Las de la lengua común no le ponen número: se lo pone Lup, para poder volver a él.
    pub(in crate::conversacion) fn empieza_a_apuntar(&mut self, cx: &App) {
        if matches!(self.hilo.ia.ficha().habla, Habla::Comun(_)) {
            let numero = Suceso::Numero(uuid::Uuid::new_v4().to_string());
            self.apunta_lo_que_hace(&numero, cx);
            self.charla.aplica(&numero);
        }
    }

    pub(in crate::conversacion) fn apunta_lo_que_hace(&mut self, suceso: &Suceso, cx: &App) {
        if !self.lleva_diario() {
            return;
        }
        match suceso {
            Suceso::Numero(numero) => {
                let numero = numero.clone();
                self.apuntador(cx).haz(move |diario| diario.mensaje(&numero));
            }
            Suceso::Herramienta { id, nombre, entrada } => {
                let (id, nombre, entrada, carpeta) = (id.clone(), nombre.clone(), entrada.clone(), self.hilo.proyecto.clone());
                self.apuntador(cx).haz(move |diario| diario.va_a(&id, &nombre, &entrada, &carpeta));
            }
            Suceso::Resultado { id, texto, error } => {
                let (id, texto, error) = (id.clone(), texto.clone(), *error);
                self.apuntador(cx).haz(move |diario| diario.hecho(&id, error, &texto));
            }
            Suceso::FinTurno { .. } | Suceso::Cerrado(_) => {
                let ultimo = self.charla.piezas.iter().rev().find_map(|pieza| match pieza {
                    Pieza::Persona { numero, .. } => numero.clone(),
                    _ => None,
                });
                // El de este turno: al empezar otro ya sería el suyo.
                let retrato = Turnos::del(self.hilo.id, cx).and_then(|turno| Some((turno.raiz.clone()?, turno.foto()?.to_string())));
                self.apuntador(cx).haz(move |diario| {
                    diario.acaba();
                    if let (Some(numero), Some((raiz, foto))) = (ultimo, retrato) {
                        diario.con_el_retrato(&numero, |ruta| del_retrato(&raiz, &foto, ruta));
                    }
                });
            }
            _ => {}
        }
    }

    pub(in crate::conversacion) fn apunta_lo_que_se_le_deja(&mut self, permiso: &Permiso, respuesta: &Respuesta, cx: &App) {
        let Some(paso) = permiso.paso.clone().filter(|_| self.lleva_diario() && permiso.clase == ClasePermiso::Accion) else { return };
        let elegida = |id: &String| permiso.opciones.iter().find(|opcion| opcion.id == *id).map(|opcion| opcion.clase);
        let deja = match respuesta {
            Respuesta::Opcion(id) => matches!(elegida(id), Some(ClaseOpcion::Permitir | ClaseOpcion::PermitirSiempre)),
            _ => false,
        };
        if !deja {
            return self.apuntador(cx).haz(move |diario| diario.negado(&paso));
        }
        // Aquí mismo, y no aparte: tiene que ser antes de que le llegue el sí.
        let carpeta = self.hilo.proyecto.clone();
        let mirados = Mirados::de(&permiso.entrada, &carpeta);
        let (nombre, entrada) = (permiso.herramienta.clone(), permiso.entrada.clone());
        self.apuntador(cx).haz(move |diario| {
            // Puede que solo lo haya dicho al pedir permiso.
            diario.va_a(&paso, &nombre, &entrada, &carpeta);
            diario.permitido(&paso, mirados);
        });
    }

    /// Al pararla, lo que estaba esperando permiso se queda sin él.
    pub(in crate::conversacion) fn apunta_que_no_se_le_deja(&mut self, cx: &App) {
        if self.lleva_diario() {
            let pasos: Vec<String> = self.permisos.iter().filter_map(|permiso| permiso.paso.clone()).collect();
            self.apuntador(cx).haz(move |diario| pasos.iter().for_each(|paso| diario.negado(paso)));
        }
    }

    /// Trabaja ahora en otra carpeta: lo apuntado es de la de antes.
    pub(in crate::conversacion) fn olvida_lo_apuntado(&mut self, cx: &App) {
        if self.lleva_diario() {
            self.apuntador(cx).haz(|diario| diario.olvida());
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::busca_en;
    use crate::copias::retrata;
    use crate::repo::en_bruto;
    use crate::repo::pruebas::{guarda_todo, pon, repo_de_usar_y_tirar};

    #[test]
    fn del_retrato_sale_como_estaba_al_mandar_el_mensaje() {
        let base = repo_de_usar_y_tirar("del-retrato");
        pon(&base, ".gitignore", "secreto.txt\n");
        pon(&base, "sub/ñu.txt", "guardado\n");
        guarda_todo(&base, "base");
        pon(&base, "sub/ñu.txt", "a mano\r\n");
        pon(&base, "suelto.txt", "sin guardar\n");
        pon(&base, "secreto.txt", "x\n");
        let foto = retrata(&base).unwrap().guardado;
        pon(&base, "sub/ñu.txt", "de la IA\n");
        let era = |ruta: &str| busca_en(&base, &foto, &base.join(ruta)).map(|bytes| String::from_utf8(bytes.unwrap()).unwrap());
        assert_eq!(era("sub\\ñu.txt").as_deref(), Some("a mano\r\n"));
        assert_eq!(era("suelto.txt").as_deref(), Some("sin guardar\n"));
        // Uno que git no sigue no está en el retrato, y eso no quiere decir que no estuviera.
        assert_eq!([era("secreto.txt"), era("no está.txt")], [None, None]);
        assert_eq!(busca_en(&base, &foto, &base.with_file_name("fuera.txt")), None);
    }

    /// Con «autocrlf», que en Windows viene puesto, git guarda todos los archivos con los mismos finales de línea.
    #[test]
    fn vuelve_con_los_finales_de_linea_que_tenia() {
        let base = repo_de_usar_y_tirar("del-retrato-finales");
        en_bruto(&base, &["config", "core.autocrlf", "true"], b"").unwrap();
        let hay = [("de linux.sh", "uno\ndos\n"), ("de windows.txt", "uno\r\ndos\r\n")];
        hay.iter().for_each(|(nombre, dice)| pon(&base, nombre, dice));
        guarda_todo(&base, "base");
        // Uno, con algo que la persona aún no ha guardado en git. Y otro que git no conoce: de ese no se sabe.
        let hay = [("de linux.sh", "uno\ndos\ntres\n"), hay[1]];
        pon(&base, hay[0].0, hay[0].1);
        pon(&base, "nuevo.sh", "uno\n");
        let foto = retrata(&base).unwrap().guardado;
        assert_eq!(busca_en(&base, &foto, &base.join("nuevo.sh")), Some(None), "está, y no se sabe con qué finales");
        for (nombre, era) in hay {
            pon(&base, nombre, "de la IA\n");
            let sale = busca_en(&base, &foto, &base.join(nombre)).flatten().map(|bytes| String::from_utf8(bytes).unwrap());
            assert_eq!(sale.as_deref(), Some(era), "{nombre}");
        }
    }
}
